use crate::app_dirs::AppDirs;
use anyhow::Result;
use flate2::read::GzDecoder;
use std::fs::File;
use std::path::PathBuf;
use tar::Archive;

use super::types::{
    DisableResult, EnableResult, InstallResult, RemoveResult, SkillInfo, SkillManifest,
};

pub struct SkillManager {
    skills_dir: PathBuf,
}

impl SkillManager {
    pub fn new(skills_dir: PathBuf) -> Self {
        Self { skills_dir }
    }

    pub fn list(&self) -> Result<Vec<SkillInfo>> {
        if !self.skills_dir.exists() {
            return Ok(vec![]);
        }

        let mut skills = Vec::new();
        for entry in std::fs::read_dir(&self.skills_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                let manifest_path = path.join("skill.toml");
                if manifest_path.exists() {
                    if let Ok(content) = std::fs::read_to_string(&manifest_path) {
                        if let Ok(manifest) = toml::from_str::<SkillManifest>(&content) {
                            skills.push(SkillInfo {
                                name: manifest.name.unwrap_or_else(|| {
                                    path.file_name()
                                        .unwrap_or_default()
                                        .to_string_lossy()
                                        .to_string()
                                }),
                                version: manifest.version,
                                description: manifest.description,
                                enabled: true,
                            });
                        }
                    }
                } else {
                    let name = path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string();
                    skills.push(SkillInfo {
                        name,
                        version: None,
                        description: None,
                        enabled: true,
                    });
                }
            }
        }

        Ok(skills)
    }

    pub fn install(&self, path: &str, _scope: Option<&str>) -> Result<InstallResult> {
        let source_path = PathBuf::from(path);
        let skill_name = source_path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let target_dir = self.skills_dir.join(&skill_name);

        if target_dir.exists() {
            return Ok(InstallResult {
                name: skill_name.clone(),
                success: false,
                error: Some(format!("Skill '{}' already installed", skill_name)),
            });
        }

        std::fs::create_dir_all(&target_dir)?;

        if source_path.is_dir() {
            copy_dir_recursive(&source_path, &target_dir)?;
        } else if path.ends_with(".zip") {
            extract_zip(&source_path, &target_dir)?;
        } else if path.ends_with(".tar.gz") || path.ends_with(".tgz") {
            extract_tar_gz(&source_path, &target_dir)?;
        } else {
            return Ok(InstallResult {
                name: skill_name.clone(),
                success: false,
                error: Some("Invalid skill path".to_string()),
            });
        }

        let manifest_path = target_dir.join("skill.toml");
        if manifest_path.exists() {
            if let Ok(content) = std::fs::read_to_string(&manifest_path) {
                if let Ok(manifest) = toml::from_str::<SkillManifest>(&content) {
                    let final_name = manifest.name.unwrap_or(skill_name.clone());
                    if final_name != skill_name {
                        let final_dir = self.skills_dir.join(&final_name);
                        std::fs::rename(&target_dir, &final_dir)?;
                        return Ok(InstallResult {
                            name: final_name,
                            success: true,
                            error: None,
                        });
                    }
                }
            }
        }

        Ok(InstallResult {
            name: skill_name,
            success: true,
            error: None,
        })
    }

    pub fn remove(&self, name: &str) -> Result<RemoveResult> {
        let skill_path = self.skills_dir.join(name);
        if !skill_path.exists() {
            return Ok(RemoveResult {
                name: name.to_string(),
                success: false,
                error: Some(format!("Skill '{}' not found", name)),
            });
        }

        std::fs::remove_dir_all(&skill_path)?;
        Ok(RemoveResult {
            name: name.to_string(),
            success: true,
            error: None,
        })
    }

    pub fn enable(&self, name: &str) -> Result<EnableResult> {
        let skill_path = self.skills_dir.join(name);
        if !skill_path.exists() {
            return Ok(EnableResult {
                name: name.to_string(),
                success: false,
                error: Some(format!("Skill '{}' not found", name)),
            });
        }

        let enabled_path = skill_path.join(".enabled");
        std::fs::write(&enabled_path, "")?;

        Ok(EnableResult {
            name: name.to_string(),
            success: true,
            error: None,
        })
    }

    pub fn disable(&self, name: &str) -> Result<DisableResult> {
        let skill_path = self.skills_dir.join(name);
        if !skill_path.exists() {
            return Ok(DisableResult {
                name: name.to_string(),
                success: false,
                error: Some(format!("Skill '{}' not found", name)),
            });
        }

        let enabled_path = skill_path.join(".enabled");
        if enabled_path.exists() {
            std::fs::remove_file(&enabled_path)?;
        }

        Ok(DisableResult {
            name: name.to_string(),
            success: true,
            error: None,
        })
    }
}

fn copy_dir_recursive(src: &PathBuf, dst: &PathBuf) -> Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if src_path.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else {
            std::fs::copy(&src_path, &dst_path)?;
        }
    }
    Ok(())
}

fn extract_zip(src: &PathBuf, dst: &PathBuf) -> Result<()> {
    let file = File::open(src)?;
    let mut archive = zip::ZipArchive::new(file)?;
    std::fs::create_dir_all(dst)?;

    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        let outpath = dst.join(file.name());

        if file.name().ends_with('/') {
            std::fs::create_dir_all(&outpath)?;
        } else {
            if let Some(parent) = outpath.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut outfile = File::create(&outpath)?;
            std::io::copy(&mut file, &mut outfile)?;
        }
    }
    Ok(())
}

fn extract_tar_gz(src: &PathBuf, dst: &PathBuf) -> Result<()> {
    let file = File::open(src)?;
    let decoder = GzDecoder::new(file);
    let mut archive = Archive::new(decoder);
    archive.unpack(dst)?;
    Ok(())
}

pub fn execute_skills_list() -> i32 {
    if let Ok(app_dirs) = AppDirs::new() {
        let manager = SkillManager::new(app_dirs.skills);
        match manager.list() {
            Ok(skills) => {
                if skills.is_empty() {
                    println!("No skills installed");
                    return 0;
                }
                println!("Installed Skills:");
                for skill in skills {
                    println!("  Name: {}", skill.name);
                    if let Some(version) = &skill.version {
                        println!("    Version: {}", version);
                    }
                    if let Some(desc) = &skill.description {
                        println!("    Description: {}", desc);
                    }
                    println!("    Enabled: {}", skill.enabled);
                    println!();
                }
                0
            }
            Err(e) => {
                eprintln!("Failed to list skills: {}", e);
                1
            }
        }
    } else {
        eprintln!("Failed to get app directories");
        1
    }
}

pub fn execute_skills_install(path: &str, scope: Option<&str>) -> i32 {
    if let Ok(app_dirs) = AppDirs::new() {
        let manager = SkillManager::new(app_dirs.skills);
        match manager.install(path, scope) {
            Ok(result) => {
                if result.success {
                    println!("Installed skill: {}", result.name);
                    0
                } else {
                    eprintln!(
                        "Failed to install skill: {}",
                        result.error.unwrap_or_default()
                    );
                    1
                }
            }
            Err(e) => {
                eprintln!("Error installing skill: {}", e);
                1
            }
        }
    } else {
        eprintln!("Failed to get app directories");
        1
    }
}

pub fn execute_skills_remove(name: &str) -> i32 {
    if let Ok(app_dirs) = AppDirs::new() {
        let manager = SkillManager::new(app_dirs.skills);
        match manager.remove(name) {
            Ok(result) => {
                if result.success {
                    println!("Removed skill: {}", result.name);
                    0
                } else {
                    eprintln!(
                        "Failed to remove skill: {}",
                        result.error.unwrap_or_default()
                    );
                    1
                }
            }
            Err(e) => {
                eprintln!("Error removing skill: {}", e);
                1
            }
        }
    } else {
        eprintln!("Failed to get app directories");
        1
    }
}

pub fn execute_skills_enable(name: &str) -> i32 {
    if let Ok(app_dirs) = AppDirs::new() {
        let manager = SkillManager::new(app_dirs.skills);
        match manager.enable(name) {
            Ok(result) => {
                if result.success {
                    println!("Enabled skill: {}", result.name);
                    0
                } else {
                    eprintln!(
                        "Failed to enable skill: {}",
                        result.error.unwrap_or_default()
                    );
                    1
                }
            }
            Err(e) => {
                eprintln!("Error enabling skill: {}", e);
                1
            }
        }
    } else {
        eprintln!("Failed to get app directories");
        1
    }
}

pub fn execute_skills_disable(name: &str) -> i32 {
    if let Ok(app_dirs) = AppDirs::new() {
        let manager = SkillManager::new(app_dirs.skills);
        match manager.disable(name) {
            Ok(result) => {
                if result.success {
                    println!("Disabled skill: {}", result.name);
                    0
                } else {
                    eprintln!(
                        "Failed to disable skill: {}",
                        result.error.unwrap_or_default()
                    );
                    1
                }
            }
            Err(e) => {
                eprintln!("Error disabling skill: {}", e);
                1
            }
        }
    } else {
        eprintln!("Failed to get app directories");
        1
    }
}

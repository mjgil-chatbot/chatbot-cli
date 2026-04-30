# TypeScript Regression Fixture

This is a regression test fixture for evaluating chatbot-cli on TypeScript projects.

## Structure

- `src/` - TypeScript source files
- `tests/` - Jest test files
- `dist/` - Compiled output

## Common Issues to Test

1. Type errors in async/await code
2. Missing type definitions
3. Import resolution failures
4. Strict null checking violations

## Setup

```bash
npm install
npm run build
npm test
```
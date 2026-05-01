# Rust

- Use explicit returns, eg. `return Ok(());` instead of `Ok(())`
- When writing complex function, make sure to include a well explained non-verbose doc string, with small comments in places that matter. if the function is not complex, still leave a small comment explaining the function in a 1-2 liner.
- Make sure to break down complex functions into smaller functions, and bigger file into smaller files with dedicated logic
- When creating components (ui or whatever). a component should always be in it's own file.
- Always create tests in tests/ files. never create tests in our normal files.
- Never use short variable names, they are unreadable. eg instead of `let n = 0`, use `let node_count = 0` (This strictness does not apply to struct fields).
- Struct fields should always have a docstring to understand what they are used for & their purpose.

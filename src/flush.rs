use crate::lexing::lexer::Lexer;
use crate::parsing::parser::Parser;
use crate::parsing::typing::Statement;
use ansi_term::Colour::{Blue, Red, Yellow};
use std::fs::{canonicalize, read_to_string};
use std::path::PathBuf;

pub fn process_file_path(raw_file_path: &str) -> Result<PathBuf, String> {
    let file_path = PathBuf::from(raw_file_path);
    let str_file_path = file_path.to_str().unwrap_or("<not valid unicode>");

    if !file_path.exists() {
        return Err(format!(
            "{}: `{}` does not exist!",
            Red.paint("[error]"),
            str_file_path
        ));
    }

    if !file_path.is_file() {
        return Err(format!(
            "{}: `{}` is not a file!",
            Red.paint("[error]"),
            str_file_path
        ));
    }

    let absolute_path = canonicalize(file_path).unwrap();

    Ok(absolute_path)
}

fn parse_file_statements(
    file_path: PathBuf,
) -> Result<Vec<Statement<'static>>, String> {
    let file_content = match read_to_string(file_path.clone()) {
        Ok(content) => Box::leak(content.into_boxed_str()) as &'static str,
        Err(e) => {
            return Err(format!(
               "{}: Could not open file: {}",
               Red.paint("[error]"),
               e
            ))
        }
    };

    let mut lexer = Lexer::new(file_content, file_path.clone());
    let tokens = match lexer.tokenize() {
        Ok(tokens) => tokens,
        Err(e) => return Err(e.to_string()),
    };

    let mut parser = Parser::new(tokens, file_path.clone());
    let statements = match parser.parse() {
        Ok(statements) => statements,
        Err(e) => return Err(e.to_string()),
    };

    Ok(statements)
}

fn resolve_loaded_statements(
    statements: Vec<Statement<'static>>,
    current_file_path: &PathBuf,
    import_stack: &mut Vec<PathBuf>,
) -> Result<Vec<Statement<'static>>, String> {
    let mut resolved_statements: Vec<Statement<'static>> = vec![];

    for statement in statements {
        match statement {
            Statement::Load(raw_path) => {
               let absolute_path = process_file_path(raw_path)?;

               if import_stack.contains(&absolute_path) {
                   println!(
                       "{}: Detected cycle import: {} is importing {} mutually",
                       Yellow.paint("[warning]"),
                       Blue.paint(current_file_path.to_string_lossy()),
                       Blue.paint(absolute_path.to_string_lossy())
                   );
                   continue;
               }

               import_stack.push(absolute_path.clone());
               let nested_statements = parse_file_statements(absolute_path.clone())?;
               let nested_resolved_statements =
                   resolve_loaded_statements(nested_statements, &absolute_path, import_stack)?;
               import_stack.pop();

               resolved_statements.extend(nested_resolved_statements);
            }
            statement => resolved_statements.push(statement),
        }
    }

    Ok(resolved_statements)
}

pub fn run_vm(
    raw_file_path: &str,
) -> Result<(), String> {
    let file_path = process_file_path(raw_file_path)?;
    let statements = parse_file_statements(file_path.clone())?;
    let mut import_stack = vec![file_path.clone()];
    let new_statements = resolve_loaded_statements(statements, &file_path, &mut import_stack)?;

    let optimized_statements = crate::compiler::optimizer::Optimizer::optimize_program(new_statements);
    let bytecode_func = crate::compiler::compiler::Compiler::compile_program(&optimized_statements, true)?;
    let mut vm = crate::vm::vm::VM::new();
    if let Err(e) = vm.run(std::rc::Rc::new(bytecode_func)) {
        return Err(format!("{}: {}", Red.paint("[error]"), e));
    }

    Ok(())
}


#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn run_vm_code(code: &str) -> crate::vm::vm::VM {
        let file_path = PathBuf::from("target/test_vm_run.flush");
        let leaked_code = Box::leak(code.to_string().into_boxed_str()) as &'static str;
        let mut lexer = Lexer::new(leaked_code, file_path.clone());
        let tokens = lexer.tokenize().unwrap();
        let mut parser = Parser::new(tokens, file_path.clone());
        let statements = parser.parse().unwrap().clone();
        let optimized_statements = crate::compiler::optimizer::Optimizer::optimize_program(statements);
        let bytecode_func = crate::compiler::compiler::Compiler::compile_program(&optimized_statements, false).unwrap();
        let mut vm = crate::vm::vm::VM::new();
        vm.run(std::rc::Rc::new(bytecode_func)).unwrap();
        vm
    }

    #[test]
    fn test_vm_precedence() {
        let vm = run_vm_code("
            def a = 2 * 3 + 4
            def b = 5 - 2 - 1
            def c = 2 * (3 + 4)
            def d = 5 - (2 - 1)
        ");
        let globals = vm.globals_map();
        assert_eq!(globals.get("a").unwrap().to_string(), "10");
        assert_eq!(globals.get("b").unwrap().to_string(), "2");
        assert_eq!(globals.get("c").unwrap().to_string(), "14");
        assert_eq!(globals.get("d").unwrap().to_string(), "4");
    }

    #[test]
    fn test_vm_trig() {
        let vm = run_vm_code("
            def t = tan(0)
            def at = atan(0)
        ");
        let globals = vm.globals_map();
        assert_eq!(globals.get("t").unwrap().to_string(), "0");
        assert_eq!(globals.get("at").unwrap().to_string(), "0");
    }

    #[test]
    fn test_vm_string_cmp() {
        let vm = run_vm_code("
            def lt = \"a\" < \"b\"
            def gt = \"abc\" > \"d\"
        ");
        let globals = vm.globals_map();
        assert_eq!(globals.get("lt").unwrap().to_string(), "true");
        assert_eq!(globals.get("gt").unwrap().to_string(), "false");
    }

    #[test]
    fn test_vm_loads_module_statements() {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base_dir = PathBuf::from(format!("target/test_vm_load_{timestamp}"));
        fs::create_dir_all(&base_dir).unwrap();

        let module_path = canonicalize(&base_dir)
            .unwrap()
            .join("module.flush");
        let main_path = canonicalize(&base_dir)
            .unwrap()
            .join("main.flush");

        fs::write(
            &module_path,
            r#"
                def add_one(n) {
                    return n + 1
                }
            "#,
        )
        .unwrap();

        fs::write(
            &main_path,
            format!(
                r#"
                load "{}"
                def result = add_one(41)
            "#,
                module_path.to_string_lossy()
            ),
        )
        .unwrap();

        let result = run_vm(main_path.to_string_lossy().as_ref());
        assert!(
            result.is_ok(),
            "expected module load to compile and run, got: {:?}",
            result
        );
    }
}

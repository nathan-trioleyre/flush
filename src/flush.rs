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

pub fn run_vm(
    raw_file_path: &str,
) -> Result<(), String> {
    let file_path = process_file_path(raw_file_path)?;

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

    let mut new_statements: Vec<Statement<'static>> = vec![];

    for statement in statements {
        if let Statement::Load(raw_path) = &statement {
            let absolute_path = process_file_path(raw_path)?;

            if absolute_path == file_path {
                println!(
                    "{}: Detected cycle import: {} is importing {} mutually",
                    Yellow.paint("[warning]"),
                    Blue.paint(file_path.to_string_lossy()),
                    Blue.paint(absolute_path.to_string_lossy())
                );
                continue;
            }
        }

        new_statements.push(statement.clone());
    }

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
}

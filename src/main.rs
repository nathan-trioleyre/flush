mod error;
mod flush;
mod lexing;
mod parsing;
mod compiler;
mod vm;
mod hash;

use ansi_term::Color::Red;
use std::env::args;

fn main() {
    let mut args_list: Vec<String> = args().collect();
    // Remove the binary name
    if !args_list.is_empty() {
        args_list.remove(0);
    }

    let mut file_path = None;

    for arg in args_list {
        if arg.starts_with('-') {
            eprintln!("{}: Unknown option: {}", Red.paint("[error]"), arg);
            return;
        } else {
            file_path = Some(arg);
        }
    }

    let raw_file_path = match file_path {
        Some(path) => path,
        None => return eprintln!("{}: Usage: flush <file_path>", Red.paint("[error]")),
    };

    if let Err(e) = flush::run_vm(&raw_file_path) {
        eprintln!("{}", e);
    }
}

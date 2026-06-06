mod ast;
mod lexer;
mod parser;

use std::collections::HashMap;
use std::io::{self, BufRead, Write};

use inkwell::context::Context;
use inkwell::values::AnyValue;

use ast::{Compiler, ExprAST};

fn main() {
    let context = Context::create();
    let mut compiler = Compiler {
        context: &context,
        builder: context.create_builder(),
        module: context.create_module("kaleidoscope"),
        named_values: HashMap::new(),
    };

    let stdin = io::stdin();
    let mut lines = stdin.lock().lines();

    prompt();
    while let Some(Ok(line)) = lines.next() {
        if !line.trim().is_empty() {
            match parser::parse(&line) {
                Ok(items) => {
                    for item in items {
                        handle(item, &mut compiler);
                    }
                }
                Err(e) => eprintln!("parse error: {e}"),
            }
        }
        prompt();
    }
}

fn prompt() {
    print!("ready> ");
    io::stdout().flush().unwrap();
}

fn handle(item: ExprAST, compiler: &mut Compiler<'_>) {
    let result = match &item {
        ExprAST::FunctionAST(f) => f.codegen(compiler),
        ExprAST::PrototypeAST(p) => p.codegen(compiler),
        _ => {
            eprintln!("unexpected top-level item: {item:?}");
            return;
        }
    };
    match result {
        Ok(func) => println!("{}", func.print_to_string().to_string()),
        Err(e) => eprintln!("codegen error: {e}"),
    }
}

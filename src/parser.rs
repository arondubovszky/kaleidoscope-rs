use std::rc::Rc;

use crate::ast::*;
use crate::lexer::Token;

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
    }

    pub fn parse(&mut self) -> Result<Vec<ExprAST>, String> {
        let mut items = Vec::new();
        loop {
            match self.peek() {
                Token::Eof => break,
                Token::Op(';') => {
                    self.advance();
                }
                Token::Def => items.push(self.parse_definition()?),
                Token::Extern => items.push(self.parse_extern()?),
                _ => items.push(self.parse_top_level_expr()?),
            }
        }
        Ok(items)
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn advance(&mut self) -> Token {
        let tok = self.tokens[self.pos].clone();
        if self.pos < self.tokens.len() - 1 {
            self.pos += 1;
        }
        tok
    }

    fn current_precedence(&self) -> i32 {
        match self.peek() {
            Token::Op('+') | Token::Op('-') => 20,
            Token::Op('*') | Token::Op('/') => 40,
            _ => -1,
        }
    }

    fn parse_expression(&mut self) -> Result<ExprAST, String> {
        let lhs = self.parse_primary()?;
        self.parse_binop_rhs(0, lhs)
    }

    fn parse_primary(&mut self) -> Result<ExprAST, String> {
        match self.peek().clone() {
            Token::Number(n) => {
                self.advance();
                Ok(ExprAST::NumberExprAST(n))
            }
            Token::Identifier(_) => self.parse_identifier_expr(),
            Token::Op('(') => self.parse_paren_expr(),
            other => Err(format!("unexpected token in expression: {other:?}")),
        }
    }

    fn parse_binop_rhs(&mut self, expr_prec: i32, mut lhs: ExprAST) -> Result<ExprAST, String> {
        loop {
            let tok_prec = self.current_precedence();
            if tok_prec < expr_prec {
                return Ok(lhs);
            }

            let op = match self.advance() {
                Token::Op(c) => to_operator(c)?,
                _ => unreachable!(),
            };

            let mut rhs = self.parse_primary()?;
            if tok_prec < self.current_precedence() {
                rhs = self.parse_binop_rhs(tok_prec + 1, rhs)?;
            }

            lhs = ExprAST::BinaryExprAST(BinaryExprNode {
                op,
                LHS: Rc::new(lhs),
                RHS: Rc::new(rhs),
            });
        }
    }

    fn parse_paren_expr(&mut self) -> Result<ExprAST, String> {
        self.advance();
        let expr = self.parse_expression()?;
        match self.advance() {
            Token::Op(')') => Ok(expr),
            other => Err(format!("expected ')', got {other:?}")),
        }
    }

    fn parse_identifier_expr(&mut self) -> Result<ExprAST, String> {
        let name = match self.advance() {
            Token::Identifier(s) => s,
            _ => unreachable!(),
        };

        if !matches!(self.peek(), Token::Op('(')) {
            return Ok(ExprAST::VariableExprAST(name));
        }

        self.advance();
        let mut args = Vec::new();
        if !matches!(self.peek(), Token::Op(')')) {
            loop {
                args.push(self.parse_expression()?);
                match self.peek() {
                    Token::Op(')') => break,
                    Token::Op(',') => {
                        self.advance();
                    }
                    other => return Err(format!("expected ')' or ',' in arguments, got {other:?}")),
                }
            }
        }
        self.advance();
        Ok(ExprAST::CallExprAST(CallExprNode { callee: name, args }))
    }

    fn parse_prototype(&mut self) -> Result<PrototypeNode, String> {
        let name = match self.advance() {
            Token::Identifier(s) => s,
            other => return Err(format!("expected function name, got {other:?}")),
        };
        match self.advance() {
            Token::Op('(') => {}
            other => return Err(format!("expected '(' in prototype, got {other:?}")),
        }
        let mut args = Vec::new();
        while let Token::Identifier(s) = self.peek().clone() {
            self.advance();
            args.push(ExprAST::VariableExprAST(s));
        }
        match self.advance() {
            Token::Op(')') => {}
            other => return Err(format!("expected ')' in prototype, got {other:?}")),
        }
        Ok(PrototypeNode { name, args })
    }

    fn parse_definition(&mut self) -> Result<ExprAST, String> {
        self.advance();
        let proto = self.parse_prototype()?;
        let body = self.parse_expression()?;
        Ok(ExprAST::FunctionAST(FunctionNode {
            proto: Rc::new(proto),
            body: Rc::new(body),
        }))
    }

    fn parse_extern(&mut self) -> Result<ExprAST, String> {
        self.advance();
        Ok(ExprAST::PrototypeAST(self.parse_prototype()?))
    }

    fn parse_top_level_expr(&mut self) -> Result<ExprAST, String> {
        let body = self.parse_expression()?;
        let proto = PrototypeNode {
            name: String::new(),
            args: Vec::new(),
        };
        Ok(ExprAST::FunctionAST(FunctionNode {
            proto: Rc::new(proto),
            body: Rc::new(body),
        }))
    }
}

fn to_operator(c: char) -> Result<ArithmeticOperator, String> {
    match c {
        '+' => Ok(ArithmeticOperator::Add),
        '-' => Ok(ArithmeticOperator::Subtract),
        '*' => Ok(ArithmeticOperator::Multiply),
        '/' => Ok(ArithmeticOperator::Divide),
        _ => Err(format!("unknown binary operator '{c}'")),
    }
}

pub fn parse(input: &str) -> Result<Vec<ExprAST>, String> {
    let tokens = crate::lexer::tokenize(input).map_err(|e| e.to_string())?;
    Parser::new(tokens).parse()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_number() {
        let items = parse("42;").unwrap();
        assert_eq!(items.len(), 1);
        let ExprAST::FunctionAST(f) = &items[0] else {
            panic!("expected function");
        };
        assert!(matches!(*f.body, ExprAST::NumberExprAST(n) if n == 42.0));
    }

    #[test]
    fn precedence() {
        // a + b * c  =>  a + (b * c)
        let items = parse("a + b * c;").unwrap();
        let ExprAST::FunctionAST(f) = &items[0] else {
            panic!()
        };
        let ExprAST::BinaryExprAST(top) = &*f.body else {
            panic!("expected binary")
        };
        assert!(matches!(top.op, ArithmeticOperator::Add));
        assert!(matches!(*top.LHS, ExprAST::VariableExprAST(_)));
        let ExprAST::BinaryExprAST(rhs) = &*top.RHS else {
            panic!("rhs should be b * c")
        };
        assert!(matches!(rhs.op, ArithmeticOperator::Multiply));
    }

    #[test]
    fn definition_and_call() {
        let items = parse("def add(a b) a + b; add(1, 2);").unwrap();
        assert_eq!(items.len(), 2);

        let ExprAST::FunctionAST(f) = &items[0] else {
            panic!()
        };
        assert_eq!(f.proto.name, "add");
        assert_eq!(f.proto.args.len(), 2);

        let ExprAST::FunctionAST(top) = &items[1] else {
            panic!()
        };
        let ExprAST::CallExprAST(call) = &*top.body else {
            panic!("expected call")
        };
        assert_eq!(call.callee, "add");
        assert_eq!(call.args.len(), 2);
    }

    #[test]
    fn extern_proto() {
        let items = parse("extern sin(x);").unwrap();
        let ExprAST::PrototypeAST(proto) = &items[0] else {
            panic!("expected prototype")
        };
        assert_eq!(proto.name, "sin");
        assert_eq!(proto.args.len(), 1);
    }

    #[test]
    fn unmatched_paren_errors() {
        assert!(parse("(1 + 2;").is_err());
    }
}

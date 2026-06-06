use pest::Parser;
use pest_derive::Parser;

#[derive(Parser)]
#[grammar = "kaleidoscope.pest"]
struct KaleidoscopeParser;

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Eof,
    Def,
    Extern,
    Identifier(String),
    Number(f64),
    Op(char),
}

pub fn tokenize(input: &str) -> Result<Vec<Token>, pest::error::Error<Rule>> {
    let pairs = KaleidoscopeParser::parse(Rule::program, input)?;
    let mut tokens = Vec::new();

    for pair in pairs {
        let token = match pair.as_rule() {
            Rule::def_kw => Token::Def,
            Rule::extern_kw => Token::Extern,
            Rule::identifier => Token::Identifier(pair.as_str().to_string()),
            Rule::number => Token::Number(pair.as_str().parse().unwrap()),
            Rule::op => Token::Op(pair.as_str().chars().next().unwrap()),
            Rule::EOI => Token::Eof,
            _ => continue,
        };
        tokens.push(token);
    }

    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keywords_and_identifiers() {
        let toks = tokenize("def extern foo").unwrap();
        assert_eq!(
            toks,
            vec![
                Token::Def,
                Token::Extern,
                Token::Identifier("foo".into()),
                Token::Eof,
            ]
        );
    }

    #[test]
    fn keyword_prefix_is_identifier() {
        let toks = tokenize("define").unwrap();
        assert_eq!(toks, vec![Token::Identifier("define".into()), Token::Eof]);
    }

    #[test]
    fn numbers() {
        let toks = tokenize("1 3.14 .5 42.").unwrap();
        assert_eq!(
            toks,
            vec![
                Token::Number(1.0),
                Token::Number(3.14),
                Token::Number(0.5),
                Token::Number(42.0),
                Token::Eof,
            ]
        );
    }

    #[test]
    fn comments_skipped() {
        let toks = tokenize("def # this is a comment\nfoo").unwrap();
        assert_eq!(
            toks,
            vec![Token::Def, Token::Identifier("foo".into()), Token::Eof]
        );
    }

    #[test]
    fn function_def() {
        let toks = tokenize("def add(a, b) a + b;").unwrap();
        assert_eq!(
            toks,
            vec![
                Token::Def,
                Token::Identifier("add".into()),
                Token::Op('('),
                Token::Identifier("a".into()),
                Token::Op(','),
                Token::Identifier("b".into()),
                Token::Op(')'),
                Token::Identifier("a".into()),
                Token::Op('+'),
                Token::Identifier("b".into()),
                Token::Op(';'),
                Token::Eof,
            ]
        );
    }
}

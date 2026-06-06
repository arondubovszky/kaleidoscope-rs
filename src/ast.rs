use inkwell::builder::Builder;
use inkwell::context::Context;
use inkwell::module::Module;
use inkwell::types::BasicMetadataTypeEnum;
use inkwell::values::{BasicMetadataValueEnum, BasicValueEnum, FunctionValue};
use std::collections::HashMap;
use std::rc::Rc;

pub struct Compiler<'ctx> {
    pub context: &'ctx Context,
    pub builder: Builder<'ctx>,
    pub module: Module<'ctx>,
    pub named_values: HashMap<String, BasicValueEnum<'ctx>>,
}

pub trait CodeGen<'ctx> {
    fn codegen(&self, c: &mut Compiler<'ctx>) -> Result<BasicValueEnum<'ctx>, String>;
}

#[derive(Debug)]
pub enum ExprAST {
    NumberExprAST(f64),
    VariableExprAST(String),
    BinaryExprAST(BinaryExprNode),
    CallExprAST(CallExprNode),
    PrototypeAST(PrototypeNode),
    FunctionAST(FunctionNode),
}

impl<'ctx> CodeGen<'ctx> for ExprAST {
    fn codegen(&self, c: &mut Compiler<'ctx>) -> Result<BasicValueEnum<'ctx>, String> {
        match self {
            ExprAST::NumberExprAST(n) => Ok(c.context.f64_type().const_float(*n).into()),
            ExprAST::VariableExprAST(name) => c
                .named_values
                .get(name)
                .copied()
                .ok_or_else(|| format!("unknown variable name: {}", name)),
            ExprAST::BinaryExprAST(expr) => {
                let l = expr.LHS.codegen(c)?.into_float_value();
                let r = expr.RHS.codegen(c)?.into_float_value();

                let res = match expr.op {
                    ArithmeticOperator::Add => c.builder.build_float_add(l, r, "addtmp"),
                    ArithmeticOperator::Subtract => c.builder.build_float_sub(l, r, "subtmp"),
                    ArithmeticOperator::Multiply => c.builder.build_float_mul(l, r, "multmp"),
                    ArithmeticOperator::Divide => c.builder.build_float_div(l, r, "divtmp"),
                }
                .map_err(|e| e.to_string())?;
                Ok(res.into())
            }
            ExprAST::CallExprAST(call) => {
                let callee_fn = c
                    .module
                    .get_function(&call.callee)
                    .ok_or_else(|| format!("unknown function: {}", call.callee))?;

                if callee_fn.count_params() as usize != call.args.len() {
                    return Err(format!("expected {} args", callee_fn.count_params()));
                }

                let mut args: Vec<BasicMetadataValueEnum<'ctx>> =
                    Vec::with_capacity(call.args.len());
                for arg in &call.args {
                    args.push(arg.codegen(c)?.into());
                }

                c.builder
                    .build_call(callee_fn, &args, "calltmp")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or_else(|| "call returned void".to_string())
            }
            _ => Err(String::from("not implemented yet")),
        }
    }
}

#[derive(Debug)]
pub enum ArithmeticOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
}

#[derive(Debug)]
#[allow(non_snake_case)]
pub struct BinaryExprNode {
    pub op: ArithmeticOperator,
    pub LHS: Rc<ExprAST>,
    pub RHS: Rc<ExprAST>,
}

#[derive(Debug)]
pub struct CallExprNode {
    pub callee: String,
    pub args: Vec<ExprAST>,
}

#[derive(Debug)]
pub struct PrototypeNode {
    pub name: String,
    pub args: Vec<ExprAST>,
}

impl<'ctx> PrototypeNode {
    pub fn codegen(&self, c: &mut Compiler<'ctx>) -> Result<FunctionValue<'ctx>, String> {
        let f64_type = c.context.f64_type();
        let param_types: Vec<BasicMetadataTypeEnum> = vec![f64_type.into(); self.args.len()];
        let fn_type = f64_type.fn_type(&param_types, false);
        let function = c.module.add_function(&self.name, fn_type, None);

        for (param, arg) in function.get_params().iter().zip(&self.args) {
            if let ExprAST::VariableExprAST(name) = arg {
                param.set_name(name);
            }
        }

        Ok(function)
    }
}

#[derive(Debug)]
pub struct FunctionNode {
    pub proto: Rc<PrototypeNode>,
    pub body: Rc<ExprAST>,
}

impl<'ctx> FunctionNode {
    pub fn codegen(&self, c: &mut Compiler<'ctx>) -> Result<FunctionValue<'ctx>, String> {
        let function = match c.module.get_function(&self.proto.name) {
            Option::Some(x) => x,
            Option::None => self.proto.codegen(c)?,
        };

        if function.count_basic_blocks() > 0 {
            return Err("function cannot be redefined".to_string());
        }

        let entry = c.context.append_basic_block(function, "entry");
        c.builder.position_at_end(entry);

        c.named_values.clear();
        for param in function.get_params() {
            let name = param.get_name().to_string_lossy().into_owned();
            c.named_values.insert(name, param);
        }

        match self.body.codegen(c) {
            Result::Ok(rval) => {
                c.builder
                    .build_return(Some(&rval))
                    .map_err(|e| e.to_string())?;
                function.verify(true);
                Ok(function)
            }
            Result::Err(e) => {
                unsafe {
                    function.delete();
                };
                Err(e)
            }
        }
    }
}

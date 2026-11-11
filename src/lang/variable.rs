use serde::{Serialize, Deserialize};

use crate::{lang::expression::{Expr, EvalExpr}};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Variable {
    Global(Expr),
    Local(Expr)
}
impl std::fmt::Display for Variable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Variable::Global(var) => write!(f, "global {var}"),
            Variable::Local(var) => write!(f, "var {var}"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VarStack {
    pub name: String,
    pub stack: Vec<EvalExpr>,
}
impl VarStack {
    pub fn len(&self) -> usize {
        self.stack.len()
    }

    pub fn get(&self) -> Option<&EvalExpr> {
        self.stack.last()
    }

    pub fn push(&mut self, value: EvalExpr) -> usize {
        self.stack.push(value);
        self.stack.len()
    }

    pub fn pop(&mut self) -> usize {
        self.stack.pop();
        self.stack.len()
    }

    pub fn set(&mut self, value: EvalExpr) {
        if let Some(last) = self.stack.last_mut() {
            *last = value;
        } else {
            self.push(value);
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VarMemory {
    pub stacks: Vec<VarStack>,
}
impl VarMemory {
    pub fn total_len(&self) -> usize {
        self.stacks.iter()
            .map(|s| s.len())
            .sum()
    }

    pub fn get_stack(&self, var: &String) -> Option<&VarStack> {
        self.stacks.iter()
            .find(|s| s.name == *var)
    }

    pub fn get_stack_mut(&mut self, var: &String) -> Option<&mut VarStack> {
        self.stacks.iter_mut()
            .find(|s| s.name == *var)
    }

    pub fn get_stack_or_new(&mut self, var: &String) -> &mut VarStack {
        if self.get_stack_mut(var).is_none() {
            self.stacks.push(VarStack { name: var.clone(), stack: Vec::new() });
        }
        self.get_stack_mut(var).unwrap()
    }

    pub fn push(&mut self, var: &String, value: EvalExpr) {
        let stack = self.get_stack_or_new(var);
        let _size = stack.push(value);
    }

    pub fn set(&mut self, var: &String, value: EvalExpr) {
        let stack = self.get_stack_or_new(var);
        stack.set(value);
    }

    pub fn pop(&mut self, var: &String) {
        let Some(stack) = self.get_stack_mut(var) else {
            return
        };

        let size = stack.pop();

        // Remove empty stack
        if size <= 0 {
            self.free(var)
        }
    }

    pub fn free(&mut self, var: &String) {
        self.stacks.retain(|s| s.name != *var);
    }

    pub fn clear(&mut self) {
        self.stacks.clear()
    }

    pub fn get(&self, var: &String) -> Option<&EvalExpr> {
        let stack = self.get_stack(var)?;
        stack.get()
    }
}
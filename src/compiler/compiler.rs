use crate::parsing::typing::{BinOp, Expr, Statement};
use crate::vm::value::{make_abc, make_abx, make_asbx, BytecodeFunction, Opcode, Value, Instruction};
use crate::hash::FastHashMap;
use std::rc::Rc;

#[derive(Default)]
pub struct CompilerScope<'a> {
    pub variables: FastHashMap<&'a str, u8>,
}

pub struct Compiler<'a> {
    scopes: Vec<CompilerScope<'a>>,
    constants: Vec<Value>,
    bytecode: Vec<Instruction>,
    reg_count: u8,
    max_reg_count: u8,
    break_jumps: Vec<Vec<usize>>, // stack of break jump lists (one list per nested loop)
    eval_main: bool,
    is_top_level: bool,
}

impl<'a> Compiler<'a> {
    pub fn new() -> Self {
        Self {
            scopes: vec![CompilerScope::default()],
            constants: vec![],
            bytecode: vec![],
            reg_count: 0,
            max_reg_count: 0,
            break_jumps: vec![],
            eval_main: false,
            is_top_level: true,
        }
    }

    fn enter_scope(&mut self) {
        self.scopes.push(CompilerScope::default());
    }

    fn exit_scope(&mut self) {
        self.scopes.pop();
    }

    fn resolve_local(&self, name: &str) -> Option<u8> {
        let skip_count = if self.is_top_level { 1 } else { 0 };
        for scope in self.scopes.iter().skip(skip_count).rev() {
            if let Some(&reg) = scope.variables.get(name) {
                return Some(reg);
            }
        }
        None
    }

    fn define_local(&mut self, name: &'a str) -> u8 {
        let reg = self.allocate_register();
        self.scopes.last_mut().unwrap().variables.insert(name, reg);
        reg
    }

    fn allocate_register(&mut self) -> u8 {
        let reg = self.reg_count;
        self.reg_count += 1;
        if self.reg_count > self.max_reg_count {
            self.max_reg_count = self.reg_count;
        }
        reg
    }

    fn add_constant(&mut self, val: Value) -> u16 {
        for (idx, constant) in self.constants.iter().enumerate() {
            if constant == &val {
                return idx as u16;
            }
        }
        self.constants.push(val);
        (self.constants.len() - 1) as u16
    }

    fn emit(&mut self, instruction: Instruction) {
        self.bytecode.push(instruction);
    }

    pub fn compile_program(statements: &[Statement<'a>], eval_main: bool) -> Result<BytecodeFunction, String> {
        let mut compiler = Compiler::new();
        compiler.eval_main = eval_main;
        for stmt in statements {
            compiler.compile_statement(stmt)?;
        }
        // Emit implicit return of None at the end
        let temp = compiler.allocate_register();
        compiler.emit(make_abc(Opcode::LoadNone, temp, 0, 0));
        compiler.emit(make_abc(Opcode::Return, temp, 0, 0));

        Ok(BytecodeFunction {
            name: "main".to_string(),
            parameter_names: vec![],
            bytecode: std::cell::RefCell::new(compiler.bytecode),
            constants: compiler.constants,
            local_count: compiler.max_reg_count as usize,
        })
    }

    fn compile_statement(&mut self, stmt: &Statement<'a>) -> Result<(), String> {
        match stmt {
            Statement::VarDef(id, expr) => {
                if self.is_top_level && self.scopes.len() == 1 {
                    if self.scopes[0].variables.contains_key(id) {
                        return Err(format!("The `{}` variable already exists!", id));
                    }
                    let temp_reg = self.reg_count;
                    let val_reg = self.compile_expr_into(expr, temp_reg)?;
                    let name_const = self.add_constant(Value::String(Rc::from(*id)));
                    self.emit(make_abx(Opcode::StoreGlobal, val_reg, name_const));
                    self.scopes[0].variables.insert(id, 255);
                } else {
                    if self.scopes.last().unwrap().variables.contains_key(id) {
                        return Err(format!("The `{}` variable already exists!", id));
                    }
                    let temp_reg = self.reg_count;
                    let val_reg = self.compile_expr_into(expr, temp_reg)?;
                    let local_reg = self.define_local(id);
                    if val_reg != local_reg {
                        self.emit(make_abc(Opcode::Move, local_reg, val_reg, 0));
                    }
                }
            }
            Statement::VarSet(id, expr) => {
                let temp_reg = self.reg_count;
                let val_reg = self.compile_expr_into(expr, temp_reg)?;
                if let Some(local_reg) = self.resolve_local(id) {
                    self.emit(make_abc(Opcode::Move, local_reg, val_reg, 0));
                } else {
                    let const_idx = self.add_constant(Value::String(Rc::from(*id)));
                    self.emit(make_abx(Opcode::StoreGlobal, val_reg, const_idx));
                }
            }
            Statement::FuncDef(name, args, body) => {
                let mut sub_compiler = Compiler::new();
                sub_compiler.is_top_level = false;
                for arg in args {
                    sub_compiler.define_local(arg);
                }
                for sub_stmt in body {
                    sub_compiler.compile_statement(sub_stmt)?;
                }
                // Emit implicit return
                let temp = sub_compiler.allocate_register();
                sub_compiler.emit(make_abc(Opcode::LoadNone, temp, 0, 0));
                sub_compiler.emit(make_abc(Opcode::Return, temp, 0, 0));

                let sub_func = BytecodeFunction {
                    name: name.to_string(),
                    parameter_names: args.iter().map(|s| s.to_string()).collect(),
                    bytecode: std::cell::RefCell::new(sub_compiler.bytecode),
                    constants: sub_compiler.constants,
                    local_count: sub_compiler.max_reg_count as usize,
                };

                let func_val = Value::Function(Rc::new(sub_func));
                let const_idx = self.add_constant(func_val);
                let dest_reg = self.allocate_register();
                self.emit(make_abx(Opcode::LoadConst, dest_reg, const_idx));

                // Bind function to name
                let name_const = self.add_constant(Value::String(Rc::from(*name)));
                self.emit(make_abx(Opcode::StoreGlobal, dest_reg, name_const));

                if self.eval_main && *name == "main" {
                    let r = self.allocate_register();
                    self.emit(make_abc(Opcode::Call, r, dest_reg, 0));
                }
            }
            Statement::If(cond, if_body, else_body) => {
                let cond_reg = self.reg_count;
                let r = self.compile_expr_into(cond, cond_reg)?;
                
                let jump_if_false_idx = self.bytecode.len();
                self.emit(make_asbx(Opcode::JumpIfFalse, r, 0));

                self.enter_scope();
                for stmt in if_body {
                    self.compile_statement(stmt)?;
                }
                self.exit_scope();

                if !else_body.is_empty() {
                    let jump_idx = self.bytecode.len();
                    self.emit(make_asbx(Opcode::Jump, 0, 0));

                    // Patch JumpIfFalse offset to point to else block start
                    let else_start_idx = self.bytecode.len();
                    let else_start_offset = (else_start_idx as isize - jump_if_false_idx as isize - 1) as i16;
                    self.bytecode[jump_if_false_idx] = make_asbx(Opcode::JumpIfFalse, r, else_start_offset);

                    self.enter_scope();
                    for stmt in else_body {
                        self.compile_statement(stmt)?;
                    }
                    self.exit_scope();

                    // Patch Jump offset past else block
                    let end_idx = self.bytecode.len();
                    let end_offset = (end_idx as isize - jump_idx as isize - 1) as i16;
                    self.bytecode[jump_idx] = make_asbx(Opcode::Jump, 0, end_offset);
                } else {
                    // Patch JumpIfFalse offset past if block
                    let end_idx = self.bytecode.len();
                    let end_offset = (end_idx as isize - jump_if_false_idx as isize - 1) as i16;
                    self.bytecode[jump_if_false_idx] = make_asbx(Opcode::JumpIfFalse, r, end_offset);
                }
            }
            Statement::While(cond, body) => {
                let loop_start = self.bytecode.len();
                let cond_reg = self.reg_count;
                let r = self.compile_expr_into(cond, cond_reg)?;

                let prep_idx = self.bytecode.len();
                self.emit(make_asbx(Opcode::JumpIfFalse, r, 0));

                self.break_jumps.push(vec![]);
                self.enter_scope();
                for stmt in body {
                    self.compile_statement(stmt)?;
                }
                self.exit_scope();

                // Loop back to loop condition evaluation
                let loop_end_idx = self.bytecode.len();
                let loop_offset = (loop_start as isize - loop_end_idx as isize - 1) as i16;
                self.emit(make_asbx(Opcode::Jump, 0, loop_offset));

                // Patch prep JumpIfFalse to jump past loop body
                let end_idx = self.bytecode.len();
                let end_offset = (end_idx as isize - prep_idx as isize - 1) as i16;
                self.bytecode[prep_idx] = make_asbx(Opcode::JumpIfFalse, r, end_offset);

                // Patch break statements
                let breaks = self.break_jumps.pop().unwrap();
                for break_idx in breaks {
                    let break_offset = (end_idx as isize - break_idx as isize - 1) as i16;
                    self.bytecode[break_idx] = make_asbx(Opcode::Jump, 0, break_offset);
                }
            }
            Statement::For(id, expr, body) => {
                // Temp allocation of list
                let r_list = self.allocate_register(); // r_start
                let _r_idx = self.allocate_register();  // r_start + 1
                let r_val = self.allocate_register();  // r_start + 2

                // Compile iterator expression into r_list
                let list_reg = self.compile_expr_into(expr, r_list)?;
                if list_reg != r_list {
                    self.emit(make_abc(Opcode::Move, r_list, list_reg, 0));
                }

                // Reserve temporary registers during loop body compilation
                self.reg_count = r_val + 1;

                // Emits a placeholder prep instruction
                let prep_idx = self.bytecode.len();
                self.emit(make_asbx(Opcode::ForPrepare, r_list, 0));

                // Declare iterator variable in loop body scope
                let r_start = r_list;
                self.break_jumps.push(vec![]);
                self.enter_scope();
                let local_it_reg = self.define_local(id);
                // The VM updates r_val (r_start+2) during iteration, so we copy it to the local_it_reg
                self.emit(make_abc(Opcode::Move, local_it_reg, r_val, 0));

                for body_stmt in body {
                    self.compile_statement(body_stmt)?;
                }
                self.exit_scope();

                // Loop instruction jumps back to loop body start (prep_idx + 1)
                let loop_idx = self.bytecode.len();
                let loop_offset = ((prep_idx as isize + 1) - loop_idx as isize - 1) as i16;
                self.emit(make_asbx(Opcode::ForLoop, r_start, loop_offset));

                // Patch prep instruction to jump past ForLoop if iterator is empty/done
                let end_idx = self.bytecode.len();
                let end_offset = (end_idx as isize - prep_idx as isize - 1) as i16;
                self.bytecode[prep_idx] = make_asbx(Opcode::ForPrepare, r_start, end_offset);

                // Patch break statements
                let breaks = self.break_jumps.pop().unwrap();
                for break_idx in breaks {
                    let break_offset = (end_idx as isize - break_idx as isize - 1) as i16;
                    self.bytecode[break_idx] = make_asbx(Opcode::Jump, 0, break_offset);
                }

                // Deallocate sequential registers by resetting reg_count
                self.reg_count = r_start;
            }
            Statement::Break => {
                if let Some(list) = self.break_jumps.last_mut() {
                    list.push(self.bytecode.len());
                    self.emit(make_asbx(Opcode::Jump, 0, 0));
                } else {
                    return Err("The break keyword cannot be used outside a loop!".to_string());
                }
            }
            Statement::Return(expr) => {
                let temp_reg = self.reg_count;
                let val_reg = self.compile_expr_into(expr, temp_reg)?;
                self.emit(make_abc(Opcode::Return, val_reg, 0, 0));
            }
            Statement::Expr(expr) => {
                let temp_reg = self.reg_count;
                self.compile_expr_into(expr, temp_reg)?;
            }
            Statement::IndexSet(coll_expr, idx_expr, val_expr) => {
                let temp_reg = self.reg_count;
                
                // Compile collection, index and value into sequential registers
                let r_coll = self.allocate_register();
                let res_coll = self.compile_expr_into(coll_expr, r_coll)?;
                if res_coll != r_coll {
                    self.emit(make_abc(Opcode::Move, r_coll, res_coll, 0));
                }
                self.reg_count = r_coll + 1;

                let r_idx = self.allocate_register();
                let res_idx = self.compile_expr_into(idx_expr, r_idx)?;
                if res_idx != r_idx {
                    self.emit(make_abc(Opcode::Move, r_idx, res_idx, 0));
                }
                self.reg_count = r_idx + 1;

                let r_val = self.allocate_register();
                let res_val = self.compile_expr_into(val_expr, r_val)?;
                if res_val != r_val {
                    self.emit(make_abc(Opcode::Move, r_val, res_val, 0));
                }

                self.emit(make_abc(Opcode::IndexSet, r_coll, r_idx, r_val));

                // Deallocate temporary registers
                self.reg_count = temp_reg;
            }
            Statement::Load(_file_path) => {
                return Err("nested load statements are not implemented in VM compiler yet".to_string());
            }
        }
        Ok(())
    }

    fn compile_expr_into(&mut self, expr: &Expr<'a>, dest_reg: u8) -> Result<u8, String> {
        let prev_reg_count = self.reg_count;

        let ret_reg = match expr {
            Expr::String(s) => {
                let const_idx = self.add_constant(Value::String(Rc::from(*s)));
                let r = if dest_reg >= self.reg_count { self.allocate_register() } else { dest_reg };
                self.emit(make_abx(Opcode::LoadConst, r, const_idx));
                r
            }
            Expr::Int(i) => {
                let const_idx = self.add_constant(Value::Int(*i));
                let r = if dest_reg >= self.reg_count { self.allocate_register() } else { dest_reg };
                self.emit(make_abx(Opcode::LoadConst, r, const_idx));
                r
            }
            Expr::Float(f) => {
                let const_idx = self.add_constant(Value::Float(*f));
                let r = if dest_reg >= self.reg_count { self.allocate_register() } else { dest_reg };
                self.emit(make_abx(Opcode::LoadConst, r, const_idx));
                r
            }
            Expr::Boolean(b) => {
                let const_idx = self.add_constant(Value::Boolean(*b));
                let r = if dest_reg >= self.reg_count { self.allocate_register() } else { dest_reg };
                self.emit(make_abx(Opcode::LoadConst, r, const_idx));
                r
            }
            Expr::Var(id) => {
                if let Some(local_reg) = self.resolve_local(id) {
                    local_reg
                } else {
                    let r = if dest_reg >= self.reg_count { self.allocate_register() } else { dest_reg };
                    let const_idx = self.add_constant(Value::String(Rc::from(*id)));
                    self.emit(make_abx(Opcode::LoadGlobal, r, const_idx));
                    r
                }
            }
            Expr::BinOp(op, left, right) => {
                let r_left = self.compile_expr_into(left, prev_reg_count)?;
                let right_dest = if r_left >= prev_reg_count { r_left + 1 } else { prev_reg_count };
                self.reg_count = right_dest;

                let r_right = self.compile_expr_into(right, right_dest)?;
                
                let r = if dest_reg >= self.reg_count { self.allocate_register() } else { dest_reg };
                let opcode = match op {
                    BinOp::Add => Opcode::Add,
                    BinOp::Sub => Opcode::Sub,
                    BinOp::Mul => Opcode::Mul,
                    BinOp::Div => Opcode::Div,
                    BinOp::FloorDiv => Opcode::FloorDiv,
                    BinOp::Mod => Opcode::Mod,
                    BinOp::Pow => Opcode::Pow,
                    BinOp::Lt => Opcode::Lt,
                    BinOp::Gt => Opcode::Gt,
                    BinOp::Eq => Opcode::Eq,
                    BinOp::Ne => Opcode::Ne,
                    BinOp::Le => Opcode::Le,
                    BinOp::Ge => Opcode::Ge,
                };
                self.emit(make_abc(opcode, r, r_left, r_right));
                r
            }
            Expr::Call(id, args) => {
                // 1. Get the callable function
                let func_reg = self.allocate_register();
                if let Some(local_reg) = self.resolve_local(id) {
                    self.emit(make_abc(Opcode::Move, func_reg, local_reg, 0));
                } else {
                    // Check if it is a builtin or a global function
                    let const_idx = self.add_constant(Value::String(Rc::from(*id)));
                    self.emit(make_abx(Opcode::LoadGlobal, func_reg, const_idx));
                }
                self.reg_count = func_reg + 1; // Reserve func_reg!

                // 2. Compile arguments sequentially
                for arg in args {
                    let arg_reg = self.allocate_register();
                    let val_reg = self.compile_expr_into(arg, arg_reg)?;
                    if val_reg != arg_reg {
                        self.emit(make_abc(Opcode::Move, arg_reg, val_reg, 0));
                    }
                    self.reg_count = arg_reg + 1; // Reserve this argument!
                }

                // 3. Emit CALL
                let r = if dest_reg >= self.reg_count { self.allocate_register() } else { dest_reg };
                self.emit(make_abc(Opcode::Call, r, func_reg, args.len() as u8));
                r
            }
            Expr::List(elements) => {
                let first_elem_reg = self.reg_count;
                for elem in elements {
                    let elem_reg = self.allocate_register();
                    let val_reg = self.compile_expr_into(elem, elem_reg)?;
                    if val_reg != elem_reg {
                        self.emit(make_abc(Opcode::Move, elem_reg, val_reg, 0));
                    }
                    self.reg_count = elem_reg + 1; // Reserve this element!
                }

                let r = if dest_reg >= self.reg_count { self.allocate_register() } else { dest_reg };
                self.emit(make_abc(Opcode::List, r, first_elem_reg, elements.len() as u8));
                r
            }
            Expr::Dictionnary(dict) => {
                let first_pair_reg = self.reg_count;
                for (key, val) in dict {
                    // Key (as constant string)
                    let key_reg = self.allocate_register();
                    let key_const_idx = self.add_constant(Value::String(Rc::from(*key)));
                    self.emit(make_abx(Opcode::LoadConst, key_reg, key_const_idx));
                    self.reg_count = key_reg + 1; // Reserve key register!

                    // Value
                    let val_reg = self.allocate_register();
                    let res_reg = self.compile_expr_into(val, val_reg)?;
                    if res_reg != val_reg {
                        self.emit(make_abc(Opcode::Move, val_reg, res_reg, 0));
                    }
                    self.reg_count = val_reg + 1; // Reserve value register!
                }

                let r = if dest_reg >= self.reg_count { self.allocate_register() } else { dest_reg };
                self.emit(make_abc(Opcode::Dict, r, first_pair_reg, dict.len() as u8));
                r
            }
            Expr::Index(coll_expr, idx_expr) => {
                let r_coll = self.compile_expr_into(coll_expr, prev_reg_count)?;
                let idx_dest = if r_coll >= prev_reg_count { r_coll + 1 } else { prev_reg_count };
                self.reg_count = idx_dest;

                let r_idx = self.compile_expr_into(idx_expr, idx_dest)?;
                let r = if dest_reg >= self.reg_count { self.allocate_register() } else { dest_reg };
                self.emit(make_abc(Opcode::Index, r, r_coll, r_idx));
                r
            }
        };

        // Reset temporary registers allocated above our destination
        self.reg_count = prev_reg_count;
        Ok(ret_reg)
    }
}

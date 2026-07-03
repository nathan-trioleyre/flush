use crate::hash::FastHashMap;
use crate::vm::value::{make_abx, BytecodeFunction, Opcode, Value, BuiltinFn};
use rand::Rng;
use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;

struct CallFrame {
    func: Rc<BytecodeFunction>,
    ip: usize,
    base_reg: usize,
    dest_reg: u8, // register in parent frame to write return value to
}

pub struct VM {
    registers: Vec<Value>,
    frames: Vec<CallFrame>,
    global_names: Vec<Rc<str>>,
    global_values: Vec<Value>,
    global_indices: FastHashMap<Rc<str>, usize>,
}

impl VM {
    pub fn new() -> Self {
        let mut vm = Self {
            registers: vec![Value::None; 8192],
            frames: vec![],
            global_names: vec![],
            global_values: vec![],
            global_indices: FastHashMap::default(),
        };
        vm.register_builtins();
        vm
    }

    fn get_or_create_global(&mut self, name: Rc<str>) -> usize {
        if let Some(&idx) = self.global_indices.get(&name) {
            idx
        } else {
            let idx = self.global_names.len();
            self.global_names.push(name.clone());
            // Check if name is a builtin
            let is_builtin = self.is_builtin(&name);
            let val = if is_builtin {
                match &*name {
                    "putStr" => Value::Builtin(BuiltinFn::PutStr),
                    "putStrLn" => Value::Builtin(BuiltinFn::PutStrLn),
                    "print" => Value::Builtin(BuiltinFn::Print),
                    "printLn" => Value::Builtin(BuiltinFn::PrintLn),
                    "flushStdout" => Value::Builtin(BuiltinFn::FlushStdout),
                    "readLine" => Value::Builtin(BuiltinFn::ReadLine),
                    "cos" => Value::Builtin(BuiltinFn::Cos),
                    "sin" => Value::Builtin(BuiltinFn::Sin),
                    "tan" => Value::Builtin(BuiltinFn::Tan),
                    "acos" => Value::Builtin(BuiltinFn::Acos),
                    "asin" => Value::Builtin(BuiltinFn::Asin),
                    "atan" => Value::Builtin(BuiltinFn::Atan),
                    "range" => Value::Builtin(BuiltinFn::Range),
                    "random" => Value::Builtin(BuiltinFn::Random),
                    "parseInt" => Value::Builtin(BuiltinFn::ParseInt),
                    "parseFloat" => Value::Builtin(BuiltinFn::ParseFloat),
                    "toString" => Value::Builtin(BuiltinFn::ToString),
                    _ => Value::None,
                }
            } else {
                Value::None
            };
            self.global_values.push(val);
            self.global_indices.insert(name, idx);
            idx
        }
    }

    fn is_builtin(&self, name: &str) -> bool {
        matches!(
            name,
            "putStr"
                | "putStrLn"
                | "print"
                | "printLn"
                | "flushStdout"
                | "readLine"
                | "cos"
                | "sin"
                | "tan"
                | "acos"
                | "asin"
                | "atan"
                | "range"
                | "random"
                | "parseInt"
                | "parseFloat"
                | "toString"
        )
    }

    fn register_builtins(&mut self) {
        let builtins = vec![
            "putStr",
            "putStrLn",
            "print",
            "printLn",
            "flushStdout",
            "readLine",
            "cos",
            "sin",
            "tan",
            "acos",
            "asin",
            "atan",
            "range",
            "random",
            "parseInt",
            "parseFloat",
            "toString",
        ];
        for builtin in builtins {
            let rc_name: Rc<str> = Rc::from(builtin);
            self.get_or_create_global(rc_name);
        }
    }

    // Helper for testing: expose globals Map representation
    #[allow(dead_code)]
    pub fn globals_map(&self) -> FastHashMap<String, Value> {
        let mut map = FastHashMap::default();
        for (i, name) in self.global_names.iter().enumerate() {
            map.insert(name.to_string(), self.global_values[i].clone());
        }
        map
    }

    pub fn run(&mut self, main_func: Rc<BytecodeFunction>) -> Result<Value, String> {
        let main_frame = CallFrame {
            func: main_func,
            ip: 0,
            base_reg: 0,
            dest_reg: 0,
        };
        self.frames.push(main_frame);

        // Ensure flat stack has enough registers for main function
        let needed = self.frames[0].func.local_count;
        if self.registers.len() < needed {
            self.registers.resize(needed, Value::None);
        }

        let mut frame_idx = 0;
        let mut ip = 0;
        let mut base = 0;

        while !self.frames.is_empty() {
            let bytecode_len = self.frames[frame_idx].func.bytecode.borrow().len();
            if ip >= bytecode_len {
                // Implicit return from function
                let dest = self.frames[frame_idx].dest_reg;
                self.frames.pop();
                if self.frames.is_empty() {
                    return Ok(Value::None);
                } else {
                    frame_idx = self.frames.len() - 1;
                    ip = self.frames[frame_idx].ip;
                    base = self.frames[frame_idx].base_reg;
                    self.registers[base + dest as usize] = Value::None;
                    continue;
                }
            }

            let ins = self.frames[frame_idx].func.bytecode.borrow()[ip];
            ip += 1;

            let op = ins.op;
            let a = ins.a;
            let b = ins.b;
            let c = ins.c;

            match op {
                Opcode::LoadConst => {
                    let val = self.frames[frame_idx].func.constants[ins.bx() as usize].clone();
                    self.registers[base + a as usize] = val;
                }
                Opcode::LoadGlobal => {
                    let name = match &self.frames[frame_idx].func.constants[ins.bx() as usize] {
                        Value::String(s) => s.clone(),
                        _ => return Err("Global name must be a string".to_string()),
                    };
                    
                    let g_idx = self.get_or_create_global(name);
                    
                    // Bytecode Inline Caching: Patch LoadGlobal instruction to LoadGlobalFast
                    self.frames[frame_idx].func.bytecode.borrow_mut()[ip - 1] = 
                        make_abx(Opcode::LoadGlobalFast, a, g_idx as u16);

                    self.registers[base + a as usize] = self.global_values[g_idx].clone();
                }
                Opcode::LoadGlobalFast => {
                    self.registers[base + a as usize] = self.global_values[ins.bx() as usize].clone();
                }
                Opcode::StoreGlobal => {
                    let name = match &self.frames[frame_idx].func.constants[ins.bx() as usize] {
                        Value::String(s) => s.clone(),
                        _ => return Err("Global name must be a string".to_string()),
                    };
                    
                    let g_idx = self.get_or_create_global(name);
                    
                    // Bytecode Inline Caching: Patch StoreGlobal instruction to StoreGlobalFast
                    self.frames[frame_idx].func.bytecode.borrow_mut()[ip - 1] = 
                        make_abx(Opcode::StoreGlobalFast, a, g_idx as u16);

                    let val = self.registers[base + a as usize].clone();
                    self.global_values[g_idx] = val;
                }
                Opcode::StoreGlobalFast => {
                    let val = self.registers[base + a as usize].clone();
                    self.global_values[ins.bx() as usize] = val;
                }
                Opcode::Move => {
                    self.registers[base + a as usize] = self.registers[base + b as usize].clone();
                }
                Opcode::Add => {
                    let left = &self.registers[base + b as usize];
                    let right = &self.registers[base + c as usize];
                    self.registers[base + a as usize] = self.add(left, right)?;
                }
                Opcode::Sub => {
                    let left = &self.registers[base + b as usize];
                    let right = &self.registers[base + c as usize];
                    self.registers[base + a as usize] = self.sub(left, right)?;
                }
                Opcode::Mul => {
                    let left = &self.registers[base + b as usize];
                    let right = &self.registers[base + c as usize];
                    self.registers[base + a as usize] = self.mul(left, right)?;
                }
                Opcode::Div => {
                    let left = &self.registers[base + b as usize];
                    let right = &self.registers[base + c as usize];
                    self.registers[base + a as usize] = self.div(left, right, false)?;
                }
                Opcode::FloorDiv => {
                    let left = &self.registers[base + b as usize];
                    let right = &self.registers[base + c as usize];
                    self.registers[base + a as usize] = self.div(left, right, true)?;
                }
                Opcode::Mod => {
                    let left = &self.registers[base + b as usize];
                    let right = &self.registers[base + c as usize];
                    self.registers[base + a as usize] = self.r#mod(left, right)?;
                }
                Opcode::Pow => {
                    let left = &self.registers[base + b as usize];
                    let right = &self.registers[base + c as usize];
                    self.registers[base + a as usize] = self.pow(left, right)?;
                }
                Opcode::Lt => {
                    let left = &self.registers[base + b as usize];
                    let right = &self.registers[base + c as usize];
                    self.registers[base + a as usize] = Value::Boolean(left < right);
                }
                Opcode::Gt => {
                    let left = &self.registers[base + b as usize];
                    let right = &self.registers[base + c as usize];
                    self.registers[base + a as usize] = Value::Boolean(left > right);
                }
                Opcode::Eq => {
                    let left = &self.registers[base + b as usize];
                    let right = &self.registers[base + c as usize];
                    self.registers[base + a as usize] = Value::Boolean(left == right);
                }
                Opcode::Ne => {
                    let left = &self.registers[base + b as usize];
                    let right = &self.registers[base + c as usize];
                    self.registers[base + a as usize] = Value::Boolean(left != right);
                }
                Opcode::Le => {
                    let left = &self.registers[base + b as usize];
                    let right = &self.registers[base + c as usize];
                    self.registers[base + a as usize] = Value::Boolean(left <= right);
                }
                Opcode::Ge => {
                    let left = &self.registers[base + b as usize];
                    let right = &self.registers[base + c as usize];
                    self.registers[base + a as usize] = Value::Boolean(left >= right);
                }
                Opcode::Jump => {
                    ip = (ip as isize + ins.sbx() as isize) as usize;
                }
                Opcode::JumpIfFalse => {
                    let val = &self.registers[base + a as usize];
                    if !val.is_truthy() {
                        ip = (ip as isize + ins.sbx() as isize) as usize;
                    }
                }
                Opcode::Call => {
                    let callable = self.registers[base + b as usize].clone();
                    let arg_count = c as usize;
                    let first_arg_idx = base + b as usize + 1;

                    match callable {
                        Value::Builtin(fn_enum) => {
                            let args = self.registers[first_arg_idx..first_arg_idx + arg_count].to_vec();
                            let ret = self.call_builtin(fn_enum, &args)?;
                            self.registers[base + a as usize] = ret;
                        }
                        Value::Function(func) => {
                            if arg_count < func.parameter_names.len() {
                                return Err(format!(
                                    "Not enough arguments for `{}`, expected `{}` given `{}`!",
                                    func.name,
                                    func.parameter_names.len(),
                                    arg_count
                                ));
                            }
                            
                            // Save current ip to the current frame before pushing a new one
                            self.frames[frame_idx].ip = ip;

                            // Push new callframe starting registers at first_arg_idx
                            let new_frame = CallFrame {
                                func: func.clone(),
                                ip: 0,
                                base_reg: first_arg_idx,
                                dest_reg: a,
                            };
                            
                            // Ensure flat stack has enough registers
                            let needed = first_arg_idx + func.local_count;
                            if self.registers.len() < needed {
                                self.registers.resize(needed, Value::None);
                            }
                            
                            self.frames.push(new_frame);
                            frame_idx = self.frames.len() - 1;
                            ip = 0;
                            base = first_arg_idx;
                        }
                        _ => return Err(format!("Cannot call non-function {:?}", callable)),
                    }
                }
                Opcode::Return => {
                    let val = self.registers[base + a as usize].clone();
                    let dest = self.frames[frame_idx].dest_reg;
                    self.frames.pop();
                    if self.frames.is_empty() {
                        return Ok(val);
                    } else {
                        frame_idx = self.frames.len() - 1;
                        ip = self.frames[frame_idx].ip;
                        base = self.frames[frame_idx].base_reg;
                        self.registers[base + dest as usize] = val;
                    }
                }
                Opcode::List => {
                    let first_elem = base + b as usize;
                    let elem_count = c as usize;
                    let elements = self.registers[first_elem..first_elem + elem_count].to_vec();
                    self.registers[base + a as usize] = Value::List(Rc::new(RefCell::new(elements)));
                }
                Opcode::Dict => {
                    let first_pair = base + b as usize;
                    let pair_count = c as usize;
                    let mut dict = FastHashMap::default();
                    for i in 0..pair_count {
                        let key_val = match &self.registers[first_pair + i * 2] {
                            Value::String(s) => s.to_string(),
                            other => return Err(format!("Dictionary key must be string, got {:?}", other)),
                        };
                        let val = self.registers[first_pair + i * 2 + 1].clone();
                        dict.insert(key_val, val);
                    }
                    self.registers[base + a as usize] = Value::Dictionary(Rc::new(RefCell::new(dict)));
                }
                Opcode::Index => {
                    let coll = &self.registers[base + b as usize];
                    let idx = &self.registers[base + c as usize];
                    self.registers[base + a as usize] = self.eval_index(coll, idx)?;
                }
                Opcode::IndexSet => {
                    let coll = &self.registers[base + a as usize];
                    let idx = &self.registers[base + b as usize];
                    let val = &self.registers[base + c as usize];
                    self.eval_index_set(coll, idx, val)?;
                }
                Opcode::LoadNone => {
                    self.registers[base + a as usize] = Value::None;
                }
                Opcode::DefineFunc => {
                    return Err("DefineFunc opcode is not handled as statement expression".to_string());
                }
                Opcode::Range => {
                    return Err("Range opcode is unused".to_string());
                }
                Opcode::ForPrepare => {
                    let r_list = base + a as usize;
                    let r_idx = base + a as usize + 1;
                    let r_val = base + a as usize + 2;

                    self.registers[r_idx] = Value::Int(0);

                    let list_val = self.registers[r_list].clone();
                    let is_empty = match &list_val {
                        Value::List(list) => {
                            let borrow = list.borrow();
                            if !borrow.is_empty() {
                                self.registers[r_val] = borrow[0].clone();
                                false
                            } else {
                                true
                            }
                        }
                        other => return Err(format!("Expected list for For loop, got {:?}", other)),
                    };

                    if is_empty {
                        ip = (ip as isize + ins.sbx() as isize) as usize;
                    }
                }
                Opcode::ForLoop => {
                    let r_list = base + a as usize;
                    let r_idx = base + a as usize + 1;
                    let r_val = base + a as usize + 2;

                    let next_idx = match &self.registers[r_idx] {
                        Value::Int(i) => i + 1,
                        _ => return Err("Internal error: For index is not an integer".to_string()),
                    };

                    self.registers[r_idx] = Value::Int(next_idx);

                    let list_val = self.registers[r_list].clone();
                    let list = match &list_val {
                        Value::List(l) => l,
                        _ => unreachable!(),
                    };

                    let borrow = list.borrow();
                    if (next_idx as usize) < borrow.len() {
                        self.registers[r_val] = borrow[next_idx as usize].clone();
                        ip = (ip as isize + ins.sbx() as isize) as usize;
                    }
                }
            }
        }

        Ok(Value::None)
    }

    fn add(&self, left: &Value, right: &Value) -> Result<Value, String> {
        Ok(match (left, right) {
            (Value::Int(l), Value::Int(r)) => Value::Int(l + r),
            (Value::Float(l), Value::Float(r)) => Value::Float(l + r),
            (Value::Int(l), Value::Float(r)) => Value::Float(*l as f64 + r),
            (Value::Float(l), Value::Int(r)) => Value::Float(l + *r as f64),
            (Value::String(l), Value::String(r)) => Value::String(Rc::from(format!("{}{}", l, r).as_str())),
            _ => return Err(format!("Cannot add {:?} and {:?}", left, right)),
        })
    }

    fn sub(&self, left: &Value, right: &Value) -> Result<Value, String> {
        Ok(match (left, right) {
            (Value::Int(l), Value::Int(r)) => Value::Int(l - r),
            (Value::Float(l), Value::Float(r)) => Value::Float(l - r),
            (Value::Int(l), Value::Float(r)) => Value::Float(*l as f64 - r),
            (Value::Float(l), Value::Int(r)) => Value::Float(l - *r as f64),
            _ => return Err(format!("Cannot subtract {:?} and {:?}", left, right)),
        })
    }

    fn mul(&self, left: &Value, right: &Value) -> Result<Value, String> {
        Ok(match (left, right) {
            (Value::Int(l), Value::Int(r)) => Value::Int(l * r),
            (Value::Float(l), Value::Float(r)) => Value::Float(l * r),
            (Value::Int(l), Value::Float(r)) => Value::Float(*l as f64 * r),
            (Value::Float(l), Value::Int(r)) => Value::Float(l * *r as f64),
            (Value::Int(l), Value::String(r)) => Value::String(Rc::from(r.repeat(*l as usize).as_str())),
            (Value::String(l), Value::Int(r)) => Value::String(Rc::from(l.repeat(*r as usize).as_str())),
            _ => return Err(format!("Cannot multiply {:?} and {:?}", left, right)),
        })
    }

    fn div(&self, left: &Value, right: &Value, floor: bool) -> Result<Value, String> {
        Ok(match (left, right) {
            (Value::Int(l), Value::Int(r)) => Value::Int(l / r),
            (Value::Float(l), Value::Float(r)) => {
                let v = l / r;
                Value::Float(if floor { v.floor() } else { v })
            }
            (Value::Int(l), Value::Float(r)) => {
                let v = *l as f64 / r;
                Value::Float(if floor { v.floor() } else { v })
            }
            (Value::Float(l), Value::Int(r)) => {
                let v = l / *r as f64;
                Value::Float(if floor { v.floor() } else { v })
            }
            _ => return Err(format!("Cannot divide {:?} and {:?}", left, right)),
        })
    }

    fn r#mod(&self, left: &Value, right: &Value) -> Result<Value, String> {
        Ok(match (left, right) {
            (Value::Int(l), Value::Int(r)) => Value::Int(l % r),
            (Value::Float(l), Value::Float(r)) => Value::Float(l % r),
            (Value::Int(l), Value::Float(r)) => Value::Float(*l as f64 % r),
            (Value::Float(l), Value::Int(r)) => Value::Float(l % *r as f64),
            _ => return Err(format!("Cannot mod {:?} and {:?}", left, right)),
        })
    }

    fn pow(&self, left: &Value, right: &Value) -> Result<Value, String> {
        Ok(match (left, right) {
            (Value::Int(l), Value::Int(r)) => Value::Int(l.pow(*r as u32)),
            (Value::Float(l), Value::Float(r)) => Value::Float(l.powf(*r)),
            (Value::Int(l), Value::Float(r)) => Value::Float((*l as f64).powf(*r)),
            (Value::Float(l), Value::Int(r)) => Value::Float(l.powf(*r as f64)),
            _ => return Err(format!("Cannot pow {:?} and {:?}", left, right)),
        })
    }

    fn eval_index(&self, coll: &Value, idx: &Value) -> Result<Value, String> {
        match (coll, idx) {
            (Value::String(s), Value::Int(i)) => {
                if *i < 0 || *i as usize >= s.chars().count() {
                    return Err(format!("Index {} out of bounds", i));
                }
                Ok(Value::String(Rc::from(s.chars().nth(*i as usize).unwrap().to_string().as_str())))
            }
            (Value::List(l), Value::Int(i)) => {
                let borrow = l.borrow();
                if *i < 0 || *i as usize >= borrow.len() {
                    return Err(format!("Index {} out of bounds", i));
                }
                Ok(borrow[*i as usize].clone())
            }
            (Value::Dictionary(d), Value::String(s)) => {
                let borrow = d.borrow();
                if let Some(v) = borrow.get(s.as_ref()) {
                    Ok(v.clone())
                } else {
                    Err(format!("Key {} not found in dictionary", s))
                }
            }
            _ => Err(format!("Cannot index {:?} with {:?}", coll, idx)),
        }
    }

    fn eval_index_set(&self, coll: &Value, idx: &Value, val: &Value) -> Result<(), String> {
        match (coll, idx) {
            (Value::List(l), Value::Int(i)) => {
                let mut borrow = l.borrow_mut();
                if *i < 0 || *i as usize >= borrow.len() {
                    return Err(format!("Index {} out of bounds", i));
                }
                borrow[*i as usize] = val.clone();
                Ok(())
            }
            (Value::Dictionary(d), Value::String(s)) => {
                d.borrow_mut().insert(s.to_string(), val.clone());
                Ok(())
            }
            _ => Err(format!("Cannot index-set {:?} with {:?}", coll, idx)),
        }
    }

    fn call_builtin(&mut self, fn_enum: BuiltinFn, args: &[Value]) -> Result<Value, String> {
        match fn_enum {
            BuiltinFn::PutStr => {
                for (i, arg) in args.iter().enumerate() {
                    let formatted = match arg {
                        Value::String(s) => s.to_string(),
                        other => other.to_string(),
                    };
                    if i == args.len() - 1 {
                        print!("{}", formatted);
                    } else {
                        print!("{} ", formatted);
                    }
                }
                Ok(Value::None)
            }
            BuiltinFn::PutStrLn => {
                self.call_builtin(BuiltinFn::PutStr, args)?;
                println!();
                Ok(Value::None)
            }
            BuiltinFn::Print => {
                for (i, arg) in args.iter().enumerate() {
                    if i == args.len() - 1 {
                        print!("{}", arg);
                    } else {
                        print!("{} ", arg);
                    }
                }
                Ok(Value::None)
            }
            BuiltinFn::PrintLn => {
                self.call_builtin(BuiltinFn::Print, args)?;
                println!();
                Ok(Value::None)
            }
            BuiltinFn::FlushStdout => {
                let _ = std::io::stdout().flush();
                Ok(Value::None)
            }
            BuiltinFn::ReadLine => {
                let mut input = String::new();
                match std::io::stdin().read_line(&mut input) {
                    Ok(_) => Ok(Value::String(Rc::from(input.trim_end()))),
                    Err(e) => Err(e.to_string()),
                }
            }
            BuiltinFn::Cos => {
                if args.is_empty() { return Err("cos needs 1 arg".to_string()); }
                Ok(match &args[0] {
                    Value::Int(i) => Value::Float((*i as f64).cos()),
                    Value::Float(f) => Value::Float(f.cos()),
                    _ => return Err("Expected number".to_string()),
                })
            }
            BuiltinFn::Sin => {
                if args.is_empty() { return Err("sin needs 1 arg".to_string()); }
                Ok(match &args[0] {
                    Value::Int(i) => Value::Float((*i as f64).sin()),
                    Value::Float(f) => Value::Float(f.sin()),
                    _ => return Err("Expected number".to_string()),
                })
            }
            BuiltinFn::Tan => {
                if args.is_empty() { return Err("tan needs 1 arg".to_string()); }
                Ok(match &args[0] {
                    Value::Int(i) => Value::Float((*i as f64).tan()),
                    Value::Float(f) => Value::Float(f.tan()),
                    _ => return Err("Expected number".to_string()),
                })
            }
            BuiltinFn::Acos => {
                if args.is_empty() { return Err("acos needs 1 arg".to_string()); }
                Ok(match &args[0] {
                    Value::Int(i) => Value::Float((*i as f64).acos()),
                    Value::Float(f) => Value::Float(f.acos()),
                    _ => return Err("Expected number".to_string()),
                })
            }
            BuiltinFn::Asin => {
                if args.is_empty() { return Err("asin needs 1 arg".to_string()); }
                Ok(match &args[0] {
                    Value::Int(i) => Value::Float((*i as f64).asin()),
                    Value::Float(f) => Value::Float(f.asin()),
                    _ => return Err("Expected number".to_string()),
                })
            }
            BuiltinFn::Atan => {
                if args.is_empty() { return Err("atan needs 1 arg".to_string()); }
                Ok(match &args[0] {
                    Value::Int(i) => Value::Float((*i as f64).atan()),
                    Value::Float(f) => Value::Float(f.atan()),
                    _ => return Err("Expected number".to_string()),
                })
            }
            BuiltinFn::Range => {
                if args.len() < 2 { return Err("range needs 2 args".to_string()); }
                match (&args[0], &args[1]) {
                    (Value::Int(start), Value::Int(stop)) => {
                        let list = (*start..*stop).map(Value::Int).collect();
                        Ok(Value::List(Rc::new(RefCell::new(list))))
                    }
                    _ => Err("range args must be integers".to_string()),
                }
            }
            BuiltinFn::Random => {
                if args.len() < 2 { return Err("random needs 2 args".to_string()); }
                let mut rng = rand::thread_rng();
                match (&args[0], &args[1]) {
                    (Value::Int(min), Value::Int(max)) => Ok(Value::Int(rng.gen_range(*min..*max))),
                    (Value::Float(min), Value::Float(max)) => Ok(Value::Float(rng.gen_range(*min..*max))),
                    (Value::Int(min), Value::Float(max)) => Ok(Value::Float(rng.gen_range((*min as f64)..*max))),
                    (Value::Float(min), Value::Int(max)) => Ok(Value::Float(rng.gen_range(*min..(*max as f64)))),
                    _ => Err("random args must be numbers".to_string()),
                }
            }
            BuiltinFn::ParseInt => {
                if args.is_empty() { return Err("parseInt needs 1 arg".to_string()); }
                match &args[0] {
                    Value::String(s) => match s.parse::<i32>() {
                        Ok(i) => Ok(Value::Int(i)),
                        Err(_) => Err(format!("Invalid integer {}", s)),
                    }
                    _ => Err("parseInt expects string".to_string()),
                }
            }
            BuiltinFn::ParseFloat => {
                if args.is_empty() { return Err("parseFloat needs 1 arg".to_string()); }
                match &args[0] {
                    Value::String(s) => match s.parse::<f64>() {
                        Ok(f) => Ok(Value::Float(f)),
                        Err(_) => Err(format!("Invalid float {}", s)),
                    }
                    _ => Err("parseFloat expects string".to_string()),
                }
            }
            BuiltinFn::ToString => {
                if args.is_empty() { return Err("toString needs 1 arg".to_string()); }
                Ok(Value::String(Rc::from(args[0].to_string())))
            }
        }
    }
}

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltinFn {
    PutStr,
    PutStrLn,
    Print,
    PrintLn,
    FlushStdout,
    ReadLine,
    Cos,
    Sin,
    Tan,
    Acos,
    Asin,
    Atan,
    Range,
    Random,
    ParseInt,
    ParseFloat,
    ToString,
}

#[derive(Clone)]
pub enum Value {
    String(Rc<str>),
    Int(i32),
    Float(f64),
    Boolean(bool),
    List(Rc<RefCell<Vec<Value>>>),
    Dictionary(Rc<RefCell<crate::hash::FastHashMap<String, Value>>>),
    Function(Rc<BytecodeFunction>),
    Builtin(BuiltinFn),
    None,
}

impl Value {
    pub fn is_truthy(&self) -> bool {
        match self {
            Value::Boolean(b) => *b,
            Value::None => false,
            _ => true,
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::String(string) => write!(f, "\"{}\"", string),
            Value::Int(int) => write!(f, "{}", int),
            Value::Float(float) => write!(f, "{}", float),
            Value::Boolean(boolean) => write!(f, "{}", boolean),
            Value::List(list) => {
                write!(f, "[")?;
                let list_borrow = list.borrow();
                for (i, expr) in list_borrow.iter().enumerate() {
                    if i == list_borrow.len() - 1 {
                        write!(f, "{}", expr)?;
                    } else {
                        write!(f, "{}, ", expr)?;
                    }
                }
                write!(f, "]")
            }
            Value::Dictionary(dict) => {
                write!(f, "{{")?;
                let dict_borrow = dict.borrow();
                for (i, key) in dict_borrow.keys().enumerate() {
                    if i == dict_borrow.keys().len() - 1 {
                        write!(f, "\"{}\": {}", key, dict_borrow.get(key).unwrap())?;
                    } else {
                        write!(f, "\"{}\": {}, ", key, dict_borrow.get(key).unwrap())?;
                    }
                }
                write!(f, "}}")
            }
            Value::Function(func) => {
                write!(f, "<function:{}#{}>", func.name, func.parameter_names.join(", "))
            }
            Value::Builtin(fn_enum) => write!(f, "<builtin: {:?}>", fn_enum),
            Value::None => write!(f, "None"),
        }
    }
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self)
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Value::String(a), Value::String(b)) => a == b,
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Float(a), Value::Float(b)) => a == b,
            (Value::Int(a), Value::Float(b)) => (*a as f64) == *b,
            (Value::Float(a), Value::Int(b)) => *a == (*b as f64),
            (Value::Boolean(a), Value::Boolean(b)) => a == b,
            (Value::None, Value::None) => true,
            _ => false,
        }
    }
}

impl PartialOrd for Value {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        match (self, other) {
            (Value::String(a), Value::String(b)) => a.partial_cmp(b),
            (Value::Int(a), Value::Int(b)) => a.partial_cmp(b),
            (Value::Float(a), Value::Float(b)) => a.partial_cmp(b),
            (Value::Int(a), Value::Float(b)) => (*a as f64).partial_cmp(b),
            (Value::Float(a), Value::Int(b)) => a.partial_cmp(&(*b as f64)),
            _ => None,
        }
    }
}

pub struct BytecodeFunction {
    pub name: String,
    pub parameter_names: Vec<String>,
    pub bytecode: RefCell<Vec<Instruction>>, // RefCell to support inline bytecode patching/caching
    pub constants: Vec<Value>,
    pub local_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Instruction {
    pub op: Opcode,
    pub a: u8,
    pub b: u8,
    pub c: u8,
}

impl Instruction {
    pub fn bx(&self) -> u16 {
        ((self.b as u16) << 8) | (self.c as u16)
    }
    pub fn sbx(&self) -> i16 {
        (self.bx() as i32 - 32768) as i16
    }
    #[allow(dead_code)]
    pub fn set_bx(&mut self, val: u16) {
        self.b = (val >> 8) as u8;
        self.c = (val & 0xFF) as u8;
    }
    #[allow(dead_code)]
    pub fn set_sbx(&mut self, val: i16) {
        self.set_bx((val as i32 + 32768) as u16);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Opcode {
    LoadConst = 1,
    LoadGlobal = 2,
    StoreGlobal = 3,
    Move = 4,
    Add = 5,
    Sub = 6,
    Mul = 7,
    Div = 8,
    FloorDiv = 9,
    Mod = 10,
    Pow = 11,
    Lt = 12,
    Gt = 13,
    Eq = 14,
    Ne = 15,
    Le = 16,
    Ge = 17,
    Jump = 18,
    JumpIfFalse = 19,
    Call = 20,
    Return = 21,
    List = 22,
    Dict = 23,
    Index = 24,
    IndexSet = 25,
    LoadNone = 26,
    #[allow(dead_code)]
    DefineFunc = 27,
    #[allow(dead_code)]
    Range = 28,
    ForPrepare = 29,
    ForLoop = 30,
    LoadGlobalFast = 31,
    StoreGlobalFast = 32,
}

// Instruction construction helpers
pub fn make_abx(op: Opcode, a: u8, bx: u16) -> Instruction {
    Instruction {
        op,
        a,
        b: (bx >> 8) as u8,
        c: (bx & 0xFF) as u8,
    }
}

pub fn make_asbx(op: Opcode, a: u8, sbx: i16) -> Instruction {
    let bx = (sbx as i32 + 32768) as u16; // offset-binary encoding for signed offset
    make_abx(op, a, bx)
}

pub fn make_abc(op: Opcode, a: u8, b: u8, c: u8) -> Instruction {
    Instruction { op, a, b, c }
}

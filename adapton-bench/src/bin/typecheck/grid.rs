#![expect(clippy::ptr_arg)]
// Straight-line bodies for the bounded general-chunking history suite.
use adapton_rs::*;
use std::rc::Rc;

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
enum Value {
    N(usize),
    P(Rc<(Value, Value)>),
    Ref(Symbol),
}
use Value::*;

fn execute(line: &String) -> Value {
    let mut words = line.split_whitespace();
    words.next();
    let result: usize = words.next().unwrap().parse().unwrap();
    let mut regs: Vec<Value> = vec![];
    while let Some(op) = words.next() {
        let mut word = || words.next().unwrap();
        let mut read = || regs[word().parse::<usize>().unwrap()].clone();
        let value = match op {
            "N" => N(word().parse().unwrap()),
            "P" => P(Rc::new((read(), read()))),
            "F" | "S" => {
                let P(p) = read() else {
                    panic!("expected pair")
                };
                if op == "F" {
                    p.0.clone()
                } else {
                    p.1.clone()
                }
            }
            "A" => {
                let (N(a), N(b)) = (read(), read()) else {
                    panic!("expected numbers")
                };
                N(a + b)
            }
            "C" => {
                let (a, b, x, y) = (read(), read(), read(), read());
                if a == b {
                    x
                } else {
                    y
                }
            }
            "R" => Ref(Symbol::text(word())),
            "G" => {
                let Ref(s) = read() else {
                    panic!("expected cell")
                };
                get(&cell_at(s))
            }
            "W" => {
                let name = Symbol::text(word());
                let v = regs[word().parse::<usize>().unwrap()].clone();
                cell(name.clone(), v);
                Ref(name)
            }
            _ => panic!("unknown instruction"),
        };
        regs.push(value);
    }
    regs[result].clone()
}

pub fn run(path: &str, output: &str) {
    set_history_mode(true);
    for line in std::fs::read_to_string(path).unwrap().lines() {
        let mut words = line.split_whitespace();
        match words.next().unwrap() {
            "I" => {
                execute(&line.to_string());
            }
            "D" => {
                let mut row = Vec::new();
                for id in words {
                    let mut values: Value = force(&thunk_at(Symbol::text(&format!("chunk{id}"))));
                    while let P(pair) = values {
                        let N(x) = pair.0 else {
                            panic!("expected number")
                        };
                        row.push(x);
                        values = pair.1.clone();
                    }
                    assert_eq!(values, N(0));
                }
                println!("OUT {row:?}");
            }
            id => {
                thunk(
                    Symbol::text(&format!("chunk{id}")),
                    execute,
                    line.to_string(),
                );
            }
        }
    }
    std::fs::write(output, history::into_json(&history())).unwrap();
}

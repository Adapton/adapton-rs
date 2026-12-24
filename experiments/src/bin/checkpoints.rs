// Interpret the bounded benchmark plans emitted by tools/check_settled.py.
use adapton_rs::*;
use std::{env, fs};
fn sym(x: &str) -> Symbol { Symbol::text(x) }

type Items = Vec<u64>;

fn demand(x: &str) -> Items {
    force(&thunk_at(sym(x)))
}

fn read(x: &str) -> Items {
    get(&cell_at(sym(x)))
}

fn join(a: &str, b: &str) -> Items {
    let mut xs = demand(a);
    xs.extend(demand(b));
    xs
}

fn compute(op: &Vec<String>) -> Items {
    let arg = |i: usize| op[i].as_str();
    let number = |i| arg(i).parse::<u64>().unwrap();
    match arg(0) {
        "leaf" => read(arg(1)),
        "merge" => {
            let mut left = demand(arg(1)).into_iter().peekable();
            let mut right = demand(arg(2)).into_iter().peekable();
            let mut out = vec![];
            while let (Some(x), Some(y)) = (left.peek(), right.peek()) {
                out.push(if x <= y { left.next() } else { right.next() }.unwrap());
            }
            out.extend(left);
            out.extend(right);
            out
        }
        "range" => demand(arg(1)).into_iter().filter(|x| (number(2)..number(3)).contains(x)).collect(),
        "join" => join(arg(1), arg(2)),
        "end" => vec![number(1)],
        "choose" => demand(if read("present") == [1] { arg(1) } else { arg(2) }),
        "gate" => if read("present") == [1] { join(arg(2), arg(3)) } else { vec![number(1)] },
        "publish" => {
            let xs = demand(arg(1));
            cell(sym("published"), xs.clone());
            xs
        }
        "first" => vec![read("published")[0]],
        "wrap" => demand(arg(1)),
        "observe" => {
            let xs = demand(arg(1));
            demand(arg(2));
            xs
        }
        _ => panic!("bad task"),
    }
}

fn main() {
    set_mode(Mode::History);
    let args: Vec<_> = env::args().collect();
    for line in fs::read_to_string(&args[1]).unwrap().lines() {
        let words: Vec<_> = line.split_whitespace().collect();
        let x = words[1];
        match words[0] {
            "cell" => { cell(sym(x), words[2..].iter().map(|n| n.parse().unwrap()).collect::<Items>()); }
            "task" => { thunk(sym(x), compute, words[2..].iter().map(|s| s.to_string()).collect()); }
            "demand" => {
                let xs = demand(x);
                if args[3] == "on" { checkpoint(&thunk_at::<Items>(sym(x))); }
                println!("OUT {xs:?}");
                println!("COUNTS {:?}", count_vector_v8());
            }
            _ => panic!("bad command"),
        }
    }
    fs::write(&args[2], history::into_json(&history())).unwrap();
}

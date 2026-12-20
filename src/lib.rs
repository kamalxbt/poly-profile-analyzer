//! Each browser analysis uses a fresh WASM instance. Input rows are in UTC order.
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
type Row = (u64, String, usize, usize, f64, f64, f64); // time, action, market, side, quantity, price, cash
#[derive(Clone, Copy)]
struct Lot {
    qty: f64,
    cost: f64,
    price: f64,
    band: usize,
    time: u64,
    seq: usize,
}
#[derive(Default)]
struct Band {
    count: usize,
    spend: f64,
    gross: f64,
    sale: f64,
    merge: f64,
    redeem: f64,
    mark: f64,
    wins: Vec<f64>,
    losses: Vec<f64>,
    flat: usize,
    hedge: f64,
}
fn stats(mut xs: Vec<f64>) -> Value {
    xs.sort_by(f64::total_cmp);
    let n = xs.len();
    if n == 0 {
        return json!([0, null, null]);
    }
    json!([
        n,
        xs.iter().sum::<f64>() / n as f64,
        (xs[n / 2] + xs[(n - 1) / 2]) / 2.
    ])
}
fn weighted(v: &mut [(u64, f64)]) -> u64 {
    v.sort_by_key(|x| x.0);
    let mut half = v.iter().map(|v| v.1).sum::<f64>() / 2.;
    for &(t, w) in v.iter() {
        half -= w;
        if half <= 0. {
            return t;
        }
    }
    0
}
fn take(q: &mut VecDeque<Lot>, mut n: f64, missing: &mut f64) -> VecDeque<Lot> {
    let mut out = VecDeque::new();
    while n > 1e-8 {
        let Some(l) = q.front_mut() else {
            *missing += n;
            break;
        };
        let qty = n.min(l.qty);
        out.push_back(Lot { qty, ..*l });
        l.qty -= qty;
        n -= qty;
        if l.qty < 1e-8 {
            q.pop_front();
        }
    }
    out
}
fn analyze(rows: Vec<Row>) -> Value {
    let mut q: HashMap<(usize, usize), VecDeque<Lot>> = HashMap::new();
    let mut bands: [Band; 11] = Default::default();
    let (mut sales, mut gaps, mut delays) = (vec![], vec![], vec![]);
    let mut holds = [[0f64; 4]; 5];
    let mut stops = [0usize; 7];
    let (mut missing, mut matched, mut cheap, mut gain) = (0., 0., 0., 0.);
    let mut matches = Vec::new();
    for (seq, (time, op, m, mut i, n, price, cash)) in rows.into_iter().enumerate() {
        if op == "REDEEM" && i == 999 {
            let amount = |k| {
                q.get(&(m, k))
                    .map_or(0., |lots| lots.iter().map(|x| x.qty).sum::<f64>())
            };
            i = usize::from(amount(1) > amount(0));
        }
        let key = (m, i);
        if op == "MARK" {
            if let Some(lots) = q.remove(&key) {
                let sum: f64 = lots.iter().map(|x| x.qty).sum();
                for l in lots {
                    bands[l.band].mark += l.qty * (cash / sum - l.cost)
                }
            }
            continue;
        }
        if n <= 0. {
            continue;
        }
        match op.as_str() {
            "BUY" | "SPLIT" => {
                let split = op == "SPLIT";
                let band = if split {
                    10
                } else {
                    ((price * 10.) as usize).min(9)
                };
                let b = &mut bands[band];
                b.count += 1;
                b.spend += cash;
                b.gross += price * n;
                let lot = Lot {
                    qty: n,
                    price,
                    band,
                    time,
                    seq,
                    cost: cash / n / if split { 2. } else { 1. },
                };
                if split {
                    for k in 0..2 {
                        q.entry((m, k)).or_default().push_back(lot)
                    }
                } else {
                    q.entry(key).or_default().push_back(lot)
                }
            }
            "SELL" | "REDEEM" => {
                for l in take(q.entry(key).or_default(), n, &mut missing) {
                    let b = &mut bands[l.band];
                    let net = l.qty * (cash / n - l.cost);
                    if op == "REDEEM" {
                        b.redeem += net;
                        continue;
                    }
                    b.sale += net;
                    if l.band == 10 || l.price <= 0. {
                        continue;
                    }
                    let ret = (price - l.price) * 100. / l.price;
                    if ret > 0. {
                        b.wins.push(ret)
                    } else if ret < 0. {
                        b.losses.push(ret);
                        stops[[5., 10., 20., 30., 50., 75.].partition_point(|x| *x <= -ret)] += 1
                    } else {
                        b.flat += 1
                    }
                    let dt = time - l.time;
                    let basis = l.qty * l.price;
                    sales.push((dt, basis));
                    let h = &mut holds[[300, 3600, 86400, 604800].partition_point(|x| *x < dt)];
                    h[0] += basis;
                    h[1] += l.qty * (price - l.price);
                    matches.push((l.seq, seq, l.qty, ret, net));
                }
            }
            "MERGE" => {
                let mut a = take(q.entry((m, 0)).or_default(), n, &mut missing);
                let mut b = take(q.entry((m, 1)).or_default(), n, &mut missing);
                while let (Some(x), Some(y)) = (a.front_mut(), b.front_mut()) {
                    let qty = x.qty.min(y.qty);
                    let (first, last) = if x.seq < y.seq { (*x, *y) } else { (*y, *x) };
                    bands[first.band].merge += qty * (cash / n - x.cost - y.cost);
                    bands[last.band].hedge += qty * last.cost;
                    if x.band != 10 && y.band != 10 {
                        let gap = last.time - first.time;
                        let gross = qty * (1. - x.price - y.price);
                        gaps.push((gap, qty));
                        delays.push((time - last.time, qty));
                        matched += qty;
                        gain += gross;
                        if gross > 0. {
                            cheap += qty
                        }
                        let h =
                            &mut holds[[300, 3600, 86400, 604800].partition_point(|x| *x < gap)];
                        h[2] += qty;
                        h[3] += gross;
                    }
                    x.qty -= qty;
                    y.qty -= qty;
                    let pop = y.qty < 1e-8;
                    if x.qty < 1e-8 {
                        a.pop_front();
                    }
                    if pop {
                        b.pop_front();
                    }
                }
            }
            _ => {}
        }
    }
    // Unmarked residual positions have no verifiable exit. Keep their cost visible.
    let residual: f64 = q.values().flatten().map(|l| l.qty * l.cost).sum();
    for l in q.values().flatten() {
        bands[l.band].mark -= l.qty * l.cost;
    }
    let out:Vec<_>=bands.into_iter().map(|b|json!({"count":b.count,"spend":b.spend,"gross":b.gross,"sale":b.sale,"merge":b.merge,"redeem":b.redeem,"mark":b.mark,"hedge":b.hedge,"net":b.sale+b.merge+b.redeem+b.mark,"wins":stats(b.wins),"losses":stats(b.losses),"flat":b.flat})).collect();
    json!({"bands":out,"holds":holds,"stops":stops,"saleTime":weighted(&mut sales),"gap":weighted(&mut gaps),"delay":weighted(&mut delays),"pairs":matched,"cheap":cheap,"pairGain":gain,"unmatched":missing,"residual":residual,"matches":matches})
}
#[cfg(target_arch = "wasm32")]
mod bridge {
    use super::*;
    use std::cell::RefCell;
    thread_local! {static BUFFER:RefCell<Vec<u8>>=const{RefCell::new(Vec::new())};}
    #[no_mangle]
    pub extern "C" fn allocate(len: usize) -> *mut u8 {
        BUFFER.with_borrow_mut(|v| {
            v.resize(len, 0);
            v.as_mut_ptr()
        })
    }
    #[no_mangle]
    pub extern "C" fn run() -> usize {
        BUFFER.with_borrow_mut(|v| {
            let result = match serde_json::from_slice(v) {
                Ok(rows) => analyze(rows),
                Err(e) => json!({"error":e.to_string()}),
            };
            *v = serde_json::to_vec(&result).unwrap();
            v.len()
        })
    }
    #[no_mangle]
    pub extern "C" fn output() -> *const u8 {
        BUFFER.with_borrow(|v| v.as_ptr())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let x=analyze(serde_json::from_str(r#"[[1,"BUY",0,0,10,0.1,1.1],[2,"SELL",0,0,5,0.2,1],[3,"BUY",0,1,5,0.7,3.5],[5,"MERGE",0,0,5,0,5]]"#).unwrap());
        assert_eq!(x["bands"][1]["wins"][0], 1);
        assert!((x["bands"][1]["net"].as_f64().unwrap() - 1.4).abs() < 1e-7);
        assert_eq!(x["gap"], 2);
        assert_eq!(x["delay"], 2);
    }
    #[test]
    fn losses_and_marks() {
        let x = analyze(
            serde_json::from_str(
                r#"[[1,"BUY",0,0,10,0.5,5],[2,"REDEEM",0,0,5,0,0],[3,"MARK",0,0,0,0,2]]"#,
            )
            .unwrap(),
        );
        assert_eq!(x["bands"][5]["net"], -3.0);
    }
}

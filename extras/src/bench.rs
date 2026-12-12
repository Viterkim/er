use er::{Er, ErContextExt, ErIteratorExt, ErResult, er_bail};
use std::{
    hint::black_box,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

const ROUNDS: usize = 25;
const ROUND: Duration = Duration::from_millis(2);

pub struct Case {
    pub table: &'static str,
    pub name: &'static str,
    run: Box<dyn Fn(u32)>,
}
impl Case {
    pub fn new<T>(
        table: &'static str,
        name: &'static str,
        run: impl Fn(u32) -> T + 'static,
    ) -> Self {
        let run = Box::new(move |calls| {
            for call in 0..calls {
                let result = run(black_box(call));

                // By reference, `black_box(result)` copies it first.
                black_box(&result);
            }
        });

        Self { table, name, run }
    }

    fn time(&self, calls: u32) -> Duration {
        let start = Instant::now();
        (self.run)(calls);
        start.elapsed()
    }
}

pub struct Row {
    pub table: &'static str,
    pub name: &'static str,
    pub nanos: f64,
    pub allocations: u64,
}

#[derive(Er)]
pub struct MeasureErr {
    pub bin: String,
}
pub fn measure(bin: &str, cases: &[Case]) -> ErResult<Vec<Row>, MeasureErr> {
    #[cfg(feature = "count")]
    if cfg!(feature = "count") {
        for case in cases {
            let used = allocation_counter::measure(|| (case.run)(1));
            println!("{}", used.count_total);
        }

        return Ok(Vec::new());
    }

    let allocations = count(bin).er(bin)?;
    let rows = cases.iter().zip(time(cases)).zip(allocations);

    Ok(rows
        .map(|((case, nanos), allocations)| Row {
            table: case.table,
            name: case.name,
            nanos,
            allocations,
        })
        .collect())
}

#[derive(Er)]
pub enum CountErr {
    #[er(default)]
    Run,
    Failed {
        code: Option<i32>,
    },
}
// Counting slows down every allocation, so it gets its own build.
fn count(bin: &str) -> ErResult<Vec<u64>, CountErr> {
    let output = Command::new(env!("CARGO"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args([
            "run",
            "--release",
            "--quiet",
            "--features",
            "count",
            "--bin",
            bin,
        ])
        .stderr(Stdio::inherit())
        .output()
        .er(())?;

    if !output.status.success() {
        er_bail!(CountErr::failed(output.status.code()));
    }

    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::parse::<u64>)
        .er_collect_all(())
}

fn time(cases: &[Case]) -> Vec<f64> {
    let calls: Vec<_> = cases
        .iter()
        .map(|case| {
            let mut calls = 100;
            while case.time(calls) < ROUND {
                calls *= 2;
            }

            calls
        })
        .collect();

    let mut samples = vec![Vec::with_capacity(ROUNDS); cases.len()];
    for round in 0..ROUNDS {
        for index in 0..cases.len() {
            let index = (index + round) % cases.len();
            let nanos = cases[index].time(calls[index]).as_nanos() as f64;
            samples[index].push(nanos / f64::from(calls[index]));
        }
    }

    samples
        .into_iter()
        .map(|mut samples| {
            samples.sort_by(f64::total_cmp);
            samples[ROUNDS / 2]
        })
        .collect()
}

pub fn print(rows: &[Row]) {
    let width = rows.iter().map(|row| row.name.len()).max().unwrap_or(0);

    for rows in rows.chunk_by(|a, b| a.table == b.table) {
        println!("\n{}\n", rows[0].table);

        for row in rows {
            let decimals = usize::from(row.nanos < 10.0);
            let s = if row.allocations == 1 { "" } else { "s" };
            println!(
                "{:width$} {:7.decimals$} ns {:5} allocation{s}",
                row.name, row.nanos, row.allocations
            );
        }
    }
}

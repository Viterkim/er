use er::{Er, ErContextExt, ErResult};

#[derive(Er)]
struct ReaderErr;

fn wait() -> ErResult<(), ReaderErr> {
    std::thread::spawn(|| ()).join().er(())
}

fn main() {}

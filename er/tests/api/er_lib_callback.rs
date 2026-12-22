use er::*;
use std::{error::Error, io};

er_lib_callback! { pub trait JobError; }

#[derive(Er)]
pub struct RunErr;

pub fn run_job<T, E: JobError<Kind>, Kind>(
    job: impl FnOnce() -> Result<T, E>,
) -> ErResult<T, RunErr> {
    JobError::user_report(job()).er(())
}

pub fn run_typed<T, E: JobError<Kind, Err: Error + Send + Sync + 'static>, Kind>(
    job: impl FnOnce() -> Result<T, E>,
) -> ErResult<T, RunErr> {
    match job() {
        Ok(value) => Ok(value),
        Err(error) => er_bail!((), error.into_user_parts()),
    }
}

pub fn start_job<T, E: JobError<Kind>, Kind>(
    job: impl FnOnce() -> Result<T, E>,
) -> Result<T, (E::Err, String)> {
    JobError::user_split(job())
}

#[derive(Er)]
pub struct SaveErr;

pub fn save() -> ErResult<(), SaveErr> {
    Err(io::Error::other("disk full")).er(())
}

#[test]
pub fn every_kind_of_error() {
    let plain = run_job(|| Err::<(), _>(io::Error::other("disk full"))).unwrap_err();
    assert_eq!(plain.er_report().matches("disk full").count(), 1);

    let tree = run_job(save).unwrap_err();
    assert!(tree.er_report().contains("disk full"));

    let text = run_job(|| Err::<(), _>("disk full")).unwrap_err();
    assert!(text.er_report().contains("disk full"));

    let typed = run_typed(save).unwrap_err();
    assert!(typed.er_contains::<SaveErr>());

    let pair = run_job(|| save().er_split()).unwrap_err();
    assert!(pair.er_report().contains("disk full"));

    let boxed = || Err::<(), Box<dyn Error>>("disk full".into());
    let (_, boxed) = start_job(boxed).unwrap_err();
    assert_eq!(boxed, "disk full");
}

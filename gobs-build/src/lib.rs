use std::{env, path::PathBuf};

use fs_extra::dir::{CopyOptions, copy};

mod shaders;

pub use shaders::*;

macro_rules! debug {
    ($($tokens: tt)*) => {
        println!("cargo:warning={}", format!($($tokens)*))
    }
}

pub fn copy_files(path: &str, dest: &str) {
    let out_dir = env::var("OUT_DIR").expect("OUT_DIR not set");

    let target = PathBuf::from(out_dir)
        .ancestors()
        .find(|p| p.ends_with("build"))
        .and_then(|p| p.parent())
        .expect("build dir not found")
        .join(dest);

    debug!("Target {target:?}");

    let mut copy_options = CopyOptions::new();
    copy_options.overwrite = true;
    copy_options.content_only = true;

    copy(path, target, &copy_options).expect("Copy files");
}

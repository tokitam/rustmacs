//! Core text-model benchmarks: large-file load, editing and search.

use std::hint::black_box;
use std::path::PathBuf;

use criterion::{Criterion, criterion_group, criterion_main};
use rustmacs_core::Buffer;
use rustmacs_core::search::search_forward;

/// About 10 MB of 80-column text.
fn sample_text() -> String {
    let line = format!("{}\n", "lorem ipsum dolor sit amet ".repeat(3));
    line.repeat(10 * 1024 * 1024 / line.len())
}

fn sample_file(text: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("rustmacs-bench-{}.txt", std::process::id()));
    std::fs::write(&path, text).unwrap();
    path
}

fn benches(c: &mut Criterion) {
    let text = sample_text();
    let path = sample_file(&text);

    c.bench_function("load_10mb", |b| {
        b.iter(|| Buffer::from_file(black_box(&path)).unwrap())
    });

    let mut buffer = Buffer::from_file(&path).unwrap();
    let middle = buffer.len_chars() / 2;
    c.bench_function("insert_delete_middle_10mb", |b| {
        b.iter(|| {
            buffer.insert(middle, "x").unwrap();
            buffer.delete(middle, middle + 1).unwrap();
            buffer.undo_boundary();
        })
    });

    let buffer = Buffer::from_text("bench", &text);
    c.bench_function("search_miss_10mb", |b| {
        b.iter(|| search_forward(buffer.rope(), 0, black_box("not present"), true))
    });

    c.bench_function("line_string_middle_10mb", |b| {
        let line = buffer.len_lines() / 2;
        b.iter(|| buffer.line_string(black_box(line)))
    });

    let _ = std::fs::remove_file(path);
}

criterion_group!(core, benches);
criterion_main!(core);

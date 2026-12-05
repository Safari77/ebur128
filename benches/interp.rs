use criterion::{Criterion, criterion_group, criterion_main};
#[cfg(feature = "c-tests")]
use std::hint::black_box;

use ebur128::interp;

pub fn criterion_benchmark(c: &mut Criterion) {
    let mut data = vec![0f32; 48_000 * 5 * 2];
    let mut accumulator = 0.0;
    let step = 2.0 * std::f32::consts::PI * 440.0 / 48_000.0;
    for out in data.as_chunks_mut::<2>().0 {
        let val = f32::sin(accumulator);
        out[0] = val;
        out[1] = val;
        accumulator += step;
    }
    let mut data_out = vec![0.0f32; 48_000 * 5 * 2 * 2];

    let mut group = c.benchmark_group("interp create: 49 taps 2 factors 2ch");

    #[cfg(feature = "c-tests")]
    unsafe {
        group.bench_function("C", |b| {
            b.iter(|| {
                let interp = interp::interp_create_c(
                    black_box(49),
                    black_box(data_out.len() / data.len()) as u32,
                    black_box(2),
                );
                interp::interp_destroy_c(interp);
            })
        });
    }
    group.bench_function("Rust", |b| {
        b.iter(|| {
            let _interp = interp::InterpF::<24, 2, [f32; 4]>::new();
        })
    });

    group.finish();

    let mut group = c.benchmark_group("interp process: 49 taps 2 factors 2ch");

    #[cfg(feature = "c-tests")]
    unsafe {
        let interp = interp::interp_create_c(
            black_box(49),
            black_box(data_out.len() / data.len()) as u32,
            black_box(2),
        );
        group.bench_function("C", |b| {
            b.iter(|| {
                interp::interp_process_c(interp, 48_000 * 5, data.as_ptr(), data_out.as_mut_ptr());
            })
        });
        interp::interp_destroy_c(interp);
    }
    {
        let mut interp = interp::InterpF::<24, 2, _>::new();
        let (data, _) = data.as_chunks::<2>();
        let (data_out, _) = data_out.as_chunks_mut::<2>();
        let (data_out_chunks, _) = data_out.as_chunks_mut::<2>();
        group.bench_function("Rust", |b| {
            b.iter(|| {
                for (input_frame, output_frames) in
                    Iterator::zip(data.iter(), data_out_chunks.iter_mut())
                {
                    output_frames.copy_from_slice(&interp.interpolate(*input_frame));
                }
            })
        });
    }

    group.finish();

    let mut group = c.benchmark_group("interp process: 49 taps 4 factors 2ch");
    let mut data_out = vec![0.0f32; 48_000 * 5 * 2 * 4];

    #[cfg(feature = "c-tests")]
    unsafe {
        let interp = interp::interp_create_c(
            black_box(49),
            black_box(data_out.len() / data.len()) as u32,
            black_box(2),
        );
        group.bench_function("C", |b| {
            b.iter(|| {
                interp::interp_process_c(interp, 48_000 * 5, data.as_ptr(), data_out.as_mut_ptr());
            })
        });
        interp::interp_destroy_c(interp);
    }
    {
        let mut interp = interp::InterpF::<12, 4, _>::new();
        let (data, _) = data.as_chunks::<2>();
        let (data_out, _) = data_out.as_chunks_mut::<2>();
        let (data_out_chunks, _) = data_out.as_chunks_mut::<4>();
        group.bench_function("Rust", |b| {
            b.iter(|| {
                for (input_frame, output_frames) in
                    Iterator::zip(data.iter(), data_out_chunks.iter_mut())
                {
                    output_frames.copy_from_slice(&interp.interpolate(*input_frame));
                }
            })
        });
    }

    group.finish();
}

criterion_group!(benches, criterion_benchmark);
criterion_main!(benches);

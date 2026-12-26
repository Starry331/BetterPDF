use std::time::Instant;

pub fn measure(
    label: &str,
    n: usize,
    mut f: impl FnMut(usize) -> Result<(), String>,
) -> Result<(), String> {
    let mut samples = Vec::new();
    for i in 0..n {
        let start = Instant::now();
        f(i)?;
        samples.push(start.elapsed().as_nanos());
    }
    samples.sort_unstable();
    println!(
        "{label} n={n} median_ns={} p95_ns={}",
        samples[n / 2],
        samples[(95 * n).div_ceil(100) - 1]
    );
    Ok(())
}

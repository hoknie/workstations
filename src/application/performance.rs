// Keep timing out of CI and out of the Portal loopback test filter.
#[test]
#[ignore = "run with just bench-release"]
fn release_workloads() {
    crate::portal::benchmarks::run();
}

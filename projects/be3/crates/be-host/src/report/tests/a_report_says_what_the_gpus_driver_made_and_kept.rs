use super::*;
use be_wasm_host::{PipelinesKept, PipelinesMade};

#[test]
fn a_report_says_what_the_gpus_driver_made_and_kept() {
    let said = |kept| {
        device::pipelines(
            true,
            Some(PipelinesMade {
                adapter: "Adreno (TM) 740".to_owned(),
                driver: "Qualcomm 512.762".to_owned(),
                made: 9,
                took: ms(41.0),
                kept,
            }),
        )
    };
    assert_eq!(device::pipelines(false, None), "no GPU to draw on\n");
    assert_eq!(device::pipelines(true, None), "the GPU is not open yet\n");
    assert_eq!(
        said(None),
        "GPU Adreno (TM) 740, driver Qualcomm 512.762, 9 pipelines made in 41 ms\n"
    );
    let kept = |before, now| {
        Some(PipelinesKept {
            before,
            reading: ms(1.24),
            now,
        })
    };
    assert_eq!(
        said(kept(0, None)),
        "GPU Adreno (TM) 740, driver Qualcomm 512.762, 9 pipelines made in 41 ms, 0 bytes of \
         them kept before, read in 1.2 ms, not looked at since\n"
    );
    assert_eq!(
        said(kept(310_000, Some(310_000))),
        "GPU Adreno (TM) 740, driver Qualcomm 512.762, 9 pipelines made in 41 ms, 310000 bytes \
         of them kept before, read in 1.2 ms, 310000 now\n"
    );
}

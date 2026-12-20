fn main() {
    let input: Vec<f32> = std::env::args()
        .skip(1)
        .map(|s| s.parse().expect("expected samples"))
        .collect();
    let samples: Vec<f32> = input.into_iter().map(|s| s * 0.5).collect();
    println!("Fixture Gain {} {:?}", env!("MG_GAIN_VERSION"), samples);
}

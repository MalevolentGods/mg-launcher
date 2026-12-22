// Check the rendered bar independently of the WebView's DOM value.
use std::path::Path;

fn fill(path: &Path) -> f64 {
    let image = image::open(path).unwrap().into_rgb8();
    let mut longest = (0, 0);
    for row in image.rows() {
        let (mut filled, mut track) = (0, 0);
        for pixel in row {
            let [r, g, b] = pixel.0;
            if r > 190 && g > 170 && b < 165 {
                if track > 0 {
                    filled = 0;
                    track = 0;
                }
                filled += 1;
            } else if r.abs_diff(65) <= 10 && g.abs_diff(71) <= 10 && b.abs_diff(80) <= 10 {
                track += 1;
                if filled > 0 && filled + track > longest.0 {
                    longest = (filled + track, filled);
                }
            } else {
                filled = 0;
                track = 0;
            }
        }
    }
    assert!(
        longest.0 > image.width() / 3,
        "Missing progress bar in {}",
        path.display()
    );
    f64::from(longest.1) / f64::from(longest.0)
}

fn main() {
    let expected: f64 = std::env::args().nth(1).unwrap().parse().unwrap();
    let mut passed = true;
    for path in std::env::args_os().skip(2) {
        let path = Path::new(&path);
        let fraction = fill(path);
        println!("{} painted {:.1}%", path.display(), 100. * fraction);
        passed &= (fraction - expected).abs() < 0.01;
    }
    assert!(
        passed,
        "Painted progress disagrees with the held Score transfer"
    );
}

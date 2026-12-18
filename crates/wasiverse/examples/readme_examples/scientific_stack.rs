use wasiverse::{RunOptions, Wasiverse};

// fit a decay curve to noisy data and find three clusters of points
const CODE: &str = r#"
import numpy as np
from scipy import optimize
from sklearn.cluster import KMeans

rng = np.random.default_rng(7)
t = np.linspace(0, 5, 200)
decay = 3 * np.exp(-0.7 * t) + rng.normal(0, 0.1, t.size)
(a, k), _ = optimize.curve_fit(lambda t, a, k: a * np.exp(-k * t), t, decay)
print(f"curve fit: a={a:.2f} k={k:.2f}")

centers = np.array([[1, 1], [5, 5], [1, 5]])
points = np.vstack([c + rng.normal(0, 0.5, (100, 2)) for c in centers])
model = KMeans(n_clusters=3, n_init=10, random_state=0).fit(points)
print("cluster centers:", sorted(model.cluster_centers_.round(1).tolist()))
"#;

fn main() -> Result<(), wasiverse::Error> {
    let wv = Wasiverse::with_options(page_options())?;
    let done = wv.run("python", &["-c", CODE], RunOptions::default())?;
    print!("{}", String::from_utf8_lossy(&done.stdout));
    Ok(())
}

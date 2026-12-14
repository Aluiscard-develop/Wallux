//! Datos del sistema para los fondos web (idea de Lively Wallpaper): uso de CPU y gráfica, memoria,
//! red y temperatura, una vez por segundo y solo mientras alguna página los escucha (`/sistema` en
//! `oyentes.rs`). Los nombres son los de Lively (`livelySystemInformation`), así sus fondos de
//! «panel» funcionan tal cual; Wallux añade la temperatura y la batería.
//!
//! Todo sale de `/proc` y `/sys`. La gráfica: `gpu_busy_percent` (AMD e Intel con `xe`); con
//! NVIDIA, `nvidia-smi` cada 2 s (un proceso corto), solo si no hay nada en `/sys`.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Lo que se mide de una vez.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Muestra {
    pub cpu: f32,
    pub gpu: Option<f32>,
    pub ram_libre_mb: u64,
    pub ram_total_mb: u64,
    /// Bytes por segundo.
    pub red_bajada: u64,
    pub red_subida: u64,
    pub temperatura: Option<f32>,
    pub bateria: Option<u8>,
}

/// Guarda lo que hace falta entre una medida y la siguiente (tiempos de CPU, bytes de red).
pub struct Medidor {
    raiz: PathBuf,
    cpu_antes: Option<(u64, u64)>,
    red_antes: Option<(u64, u64, Instant)>,
    pub nombre_cpu: String,
    pub nombre_gpu: String,
    nvidia: bool,
    gpu_nvidia: Option<(f32, Instant)>,
}

impl Medidor {
    pub fn nuevo() -> Self {
        Self::en(Path::new("/"))
    }

    /// Con otra raíz en vez de `/` (las pruebas).
    pub fn en(raiz: &Path) -> Self {
        let leer = |r: &str| std::fs::read_to_string(raiz.join(r)).unwrap_or_default();
        let cpu = leer("proc/cpuinfo")
            .lines()
            .find_map(|l| l.strip_prefix("model name"))
            .and_then(|l| l.split_once(':'))
            .map(|(_, n)| n.trim().to_owned())
            .unwrap_or_default();
        let nvidia = raiz.join("proc/driver/nvidia/version").is_file();
        let gpu = if nvidia {
            std::fs::read_dir(raiz.join("proc/driver/nvidia/gpus"))
                .into_iter()
                .flatten()
                .flatten()
                .find_map(|e| {
                    std::fs::read_to_string(e.path().join("information"))
                        .ok()?
                        .lines()
                        .find_map(|l| l.strip_prefix("Model:"))
                        .map(|m| m.trim().to_owned())
                })
                .unwrap_or_else(|| "NVIDIA".into())
        } else {
            String::new()
        };
        Self {
            raiz: raiz.to_path_buf(),
            cpu_antes: None,
            red_antes: None,
            nombre_cpu: cpu,
            nombre_gpu: gpu,
            nvidia,
            gpu_nvidia: None,
        }
    }

    fn leer(&self, ruta: &str) -> String {
        std::fs::read_to_string(self.raiz.join(ruta)).unwrap_or_default()
    }

    /// Una medida. La CPU y la red son la media desde la anterior (la primera vez, 0).
    pub fn medir(&mut self) -> Muestra {
        let mut m = Muestra::default();
        // CPU: «cpu  user nice system idle iowait irq softirq steal …».
        if let Some(linea) = self.leer("proc/stat").lines().next() {
            let v: Vec<u64> = linea
                .split_whitespace()
                .skip(1)
                .filter_map(|t| t.parse().ok())
                .collect();
            let total: u64 = v.iter().take(8).sum();
            let ociosa = v.get(3).copied().unwrap_or(0) + v.get(4).copied().unwrap_or(0);
            if let Some((t0, o0)) = self.cpu_antes
                && total > t0
            {
                #[allow(clippy::cast_precision_loss)] // diferencias pequeñas
                let uso = 1.0 - (ociosa.saturating_sub(o0)) as f32 / (total - t0) as f32;
                m.cpu = (uso * 100.0).clamp(0.0, 100.0);
            }
            self.cpu_antes = Some((total, ociosa));
        }
        // Memoria en kB.
        let meminfo = self.leer("proc/meminfo");
        let campo = |nombre: &str| {
            meminfo
                .lines()
                .find_map(|l| l.strip_prefix(nombre))
                .and_then(|r| r.split_whitespace().next()?.parse::<u64>().ok())
                .unwrap_or(0)
        };
        m.ram_total_mb = campo("MemTotal:") / 1024;
        m.ram_libre_mb = campo("MemAvailable:") / 1024;
        // Red: todas las interfaces menos `lo`.
        let (mut bajada, mut subida) = (0u64, 0u64);
        for linea in self.leer("proc/net/dev").lines().skip(2) {
            let Some((nombre, datos)) = linea.split_once(':') else {
                continue;
            };
            if nombre.trim() == "lo" {
                continue;
            }
            let v: Vec<u64> = datos
                .split_whitespace()
                .filter_map(|t| t.parse().ok())
                .collect();
            bajada += v.first().copied().unwrap_or(0);
            subida += v.get(8).copied().unwrap_or(0);
        }
        let ahora = Instant::now();
        if let Some((b0, s0, t0)) = self.red_antes {
            let s = ahora.duration_since(t0).as_secs_f64().max(0.001);
            // Bytes por segundo: caben de sobra en f64 y vuelven a u64.
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                clippy::cast_precision_loss
            )]
            {
                m.red_bajada = (bajada.saturating_sub(b0) as f64 / s) as u64;
                m.red_subida = (subida.saturating_sub(s0) as f64 / s) as u64;
            }
        }
        self.red_antes = Some((bajada, subida, ahora));
        m.gpu = self.gpu();
        m.temperatura = self.temperatura();
        m.bateria = std::fs::read_dir(self.raiz.join("sys/class/power_supply"))
            .into_iter()
            .flatten()
            .flatten()
            .find_map(|e| {
                let tipo = std::fs::read_to_string(e.path().join("type")).ok()?;
                (tipo.trim() == "Battery").then_some(())?;
                std::fs::read_to_string(e.path().join("capacity"))
                    .ok()?
                    .trim()
                    .parse()
                    .ok()
            });
        m
    }

    fn gpu(&mut self) -> Option<f32> {
        let drm = std::fs::read_dir(self.raiz.join("sys/class/drm"))
            .into_iter()
            .flatten()
            .flatten()
            .find_map(|e| {
                std::fs::read_to_string(e.path().join("device/gpu_busy_percent"))
                    .ok()?
                    .trim()
                    .parse::<f32>()
                    .ok()
            });
        if drm.is_some() || !self.nvidia {
            return drm;
        }
        if let Some((v, cuando)) = self.gpu_nvidia
            && cuando.elapsed() < Duration::from_secs(2)
        {
            return Some(v);
        }
        let salida = std::process::Command::new("nvidia-smi")
            .args([
                "--query-gpu=utilization.gpu",
                "--format=csv,noheader,nounits",
            ])
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        let v: f32 = String::from_utf8_lossy(&salida.stdout)
            .lines()
            .next()?
            .trim()
            .parse()
            .ok()?;
        self.gpu_nvidia = Some((v, Instant::now()));
        Some(v)
    }

    /// La del procesador: un sensor `k10temp`, `coretemp` o `zenpower`; si no, la primera zona
    /// térmica.
    fn temperatura(&self) -> Option<f32> {
        let hwmon = std::fs::read_dir(self.raiz.join("sys/class/hwmon"))
            .into_iter()
            .flatten()
            .flatten()
            .find_map(|e| {
                let nombre = std::fs::read_to_string(e.path().join("name")).ok()?;
                ["k10temp", "coretemp", "zenpower", "cpu_thermal"]
                    .contains(&nombre.trim())
                    .then_some(())?;
                std::fs::read_to_string(e.path().join("temp1_input")).ok()
            })
            .or_else(|| self.leer("sys/class/thermal/thermal_zone0/temp").into());
        hwmon?.trim().parse::<f32>().ok().map(|m| m / 1000.0)
    }
}

/// La medida en JSON con los nombres de Lively (y los de Wallux al final).
pub fn json(m: &Muestra, medidor: &Medidor) -> String {
    serde_json::json!({
        "NameCpu": medidor.nombre_cpu,
        "NameGpu": medidor.nombre_gpu,
        "CurrentCpu": m.cpu,
        "CurrentGpu3D": m.gpu.unwrap_or(0.0),
        "CurrentRamAvail": m.ram_libre_mb,
        "TotalRam": m.ram_total_mb,
        "CurrentNetDown": m.red_bajada,
        "CurrentNetUp": m.red_subida,
        "Temperatura": m.temperatura,
        "Bateria": m.bateria,
    })
    .to_string()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn escribir(raiz: &Path, ruta: &str, texto: &str) {
        let r = raiz.join(ruta);
        std::fs::create_dir_all(r.parent().unwrap()).unwrap();
        std::fs::write(r, texto).unwrap();
    }

    #[test]
    fn mide_cpu_memoria_red_y_sensores() {
        let dir = std::env::temp_dir().join(format!("wallux-sistema-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        escribir(
            &dir,
            "proc/cpuinfo",
            "processor : 0\nmodel name\t: AMD Ryzen 7\n",
        );
        escribir(&dir, "proc/stat", "cpu  100 0 100 700 100 0 0 0 0 0\n");
        escribir(
            &dir,
            "proc/meminfo",
            "MemTotal: 16384000 kB\nMemAvailable: 8192000 kB\n",
        );
        let red = |b: u64, s: u64| {
            format!(
                "Inter-|\n face |\n    lo: 999 0 0 0 0 0 0 0 999 0 0 0 0 0 0 0\n  eth0: {b} 0 0 0 0 0 0 0 {s} 0 0 0 0 0 0 0\n"
            )
        };
        escribir(&dir, "proc/net/dev", &red(1000, 500));
        escribir(&dir, "sys/class/drm/card1/device/gpu_busy_percent", "37\n");
        escribir(&dir, "sys/class/hwmon/hwmon2/name", "k10temp\n");
        escribir(&dir, "sys/class/hwmon/hwmon2/temp1_input", "52500\n");
        escribir(&dir, "sys/class/power_supply/BAT0/type", "Battery\n");
        escribir(&dir, "sys/class/power_supply/BAT0/capacity", "81\n");

        let mut m = Medidor::en(&dir);
        assert_eq!(m.nombre_cpu, "AMD Ryzen 7");
        let primera = m.medir();
        assert!(primera.cpu.abs() < f32::EPSILON);
        assert_eq!((primera.ram_total_mb, primera.ram_libre_mb), (16000, 8000));
        assert_eq!(primera.gpu, Some(37.0));
        assert_eq!(primera.temperatura, Some(52.5));
        assert_eq!(primera.bateria, Some(81));
        // 1000 ticks más, 250 de ellos ociosos: 75 % de uso.
        escribir(&dir, "proc/stat", "cpu  500 0 450 900 150 0 0 0 0 0\n");
        escribir(&dir, "proc/net/dev", &red(3000, 500));
        let segunda = m.medir();
        assert!((segunda.cpu - 75.0).abs() < 0.01, "{}", segunda.cpu);
        assert!(segunda.red_bajada > 0 && segunda.red_subida == 0);
        let v: serde_json::Value = serde_json::from_str(&json(&segunda, &m)).unwrap();
        assert_eq!(v["NameCpu"], "AMD Ryzen 7");
        assert_eq!(v["TotalRam"], 16000);
        assert_eq!(v["Bateria"], 81);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

use rten::{Model, NodeId, RunOptions, ThreadPool};
use rten_tensor::NdTensor;
use rten_tensor::prelude::*;
use std::{
    io::{Read, Write},
    process::ExitCode,
    sync::Arc,
};

const TALK: u32 = 1;
const LICENCES: &str = include_str!("../THIRD-PARTY.txt");
const OWN: &str = include_str!("../../LICENSE");
const USE: &str = "This program belongs to PostyFrames, which starts it by itself: postyframes cutout clip.mp4 -o person.webm\nBy hand: postyframes-cutout MODEL.onnx WIDTH HEIGHT THREADS, or postyframes-cutout licences";

struct Part {
    model: Model,
    picture: NodeId,
    mask: NodeId,
    wide: usize,
    high: usize,
    threads: Arc<ThreadPool>,
}

impl Part {
    fn open(args: &[String]) -> Result<Part, String> {
        let [file, wide, high, threads] = args else { return Err(USE.into()) };
        let number = |s: &String, most: usize| s.parse::<usize>().ok().filter(|n| (1..=most).contains(n)).ok_or(format!("{s} is not a whole number from 1 to {most}"));
        let (wide, high, threads) = (number(wide, 4096)?, number(high, 4096)?, number(threads, 512)?);
        let model = Model::load_file(file).map_err(|e| format!("the model can't be read: {e}"))?;
        let (picture, mask) = match (model.input_ids(), model.output_ids()) {
            ([picture], [mask, ..]) => (*picture, *mask),
            _ => return Err("the model does not take one picture and give one mask".into()),
        };
        Ok(Part { model, picture, mask, wide, high, threads: Arc::new(ThreadPool::with_num_threads(threads)) })
    }

    fn cut(&self, picture: &[u8]) -> Result<Vec<u8>, String> {
        let size = self.wide * self.high;
        let mut planes = vec![0f32; size * 3];
        for (i, p) in picture.chunks_exact(3).enumerate() {
            for (c, v) in p.iter().enumerate() {
                planes[c * size + i] = *v as f32 / 255.0;
            }
        }
        let input = NdTensor::from_data([1, 3, self.high, self.wide], planes);
        let how = RunOptions::default().with_thread_pool(Some(self.threads.clone()));
        let out = self.model.run(vec![(self.picture, input.view().into())], &[self.mask], Some(how)).map_err(|e| format!("the model stopped: {e}"))?;
        let mask: NdTensor<f32, 4> = out.into_iter().next().ok_or("the model gave no mask")?.try_into().map_err(|_| "the model gave no mask of numbers")?;
        if mask.shape() != [1, 1, self.high, self.wide] {
            return Err(format!("the model gave a mask of the shape {:?}, not {} x {}", mask.shape(), self.wide, self.high));
        }
        Ok(mask.iter().map(|v| (v * 255.0 + 0.5) as u8).collect())
    }
}

fn work(args: &[String]) -> Result<(), String> {
    let (mut from, mut to) = (std::io::stdin().lock(), std::io::stdout().lock());
    let mut say = |b: &[u8]| to.write_all(b).and_then(|_| to.flush()).map_err(|e| e.to_string());
    if args.len() == 4 {
        say(format!("postyframes-cutout {TALK}\n").as_bytes())?;
    }
    let part = Part::open(args)?;
    say(b"ready\n")?;
    let mut picture = vec![0u8; part.wide * part.high * 3];
    loop {
        match from.read(&mut picture[..1]) {
            Ok(0) => return Ok(()),
            Ok(_) => {}
            Err(e) => return Err(e.to_string()),
        }
        from.read_exact(&mut picture[1..]).map_err(|_| "a picture arrived only in part")?;
        say(&part.cut(&picture)?)?;
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args == ["licences"] {
        println!("{OWN}\n{LICENCES}");
        return ExitCode::SUCCESS;
    }
    match work(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::from(1)
        }
    }
}

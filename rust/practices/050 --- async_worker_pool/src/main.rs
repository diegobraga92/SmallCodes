use std::{error::Error, time::Duration};

use tokio::task::JoinSet;

async fn process_file(path: String) -> Result<usize, Box<dyn Error + Send + Sync>> {
    let contents = tokio::task::spawn_blocking(move || std::fs::read_to_string(path)).await??;

    let line_count = tokio::task::spawn_blocking(move || {
        std::thread::sleep(Duration::from_millis(10));
        contents.lines().count()
    })
    .await?;

    Ok(line_count)
}

pub async fn process_all_files(paths: Vec<String>) -> Vec<Result<usize, String>> {
    let mut set = JoinSet::new();
    let semaphore = std::sync::Arc::new(tokio::sync::Semaphore::new(4));

    for path in paths {
        let permit = semaphore.clone().acquire_owned().await.unwrap();
        set.spawn(async move {
            let _permit = permit;
            process_file(path).await.map_err(|e| e.to_string())
        });
    }

    let mut results = Vec::new();
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok(Ok(count)) => results.push(Ok(count)),
            Ok(Err(e)) => results.push(Err(e)),
            Err(join_err) => results.push(Err(format!("Task panicked: {join_err}"))),
        }
    }

    results
}

#[tokio::main]
async fn main() {
    let dir = std::env::temp_dir().join(format!("join_set_demo_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();

    let mut paths = Vec::new();

    for i in 0..10u32 {
        let path = dir.join(format!("file_{i}.txt"));
        let content: String = (0..=(i * 10)).map(|n| format!("line {n}\n")).collect();
        std::fs::write(&path, content).expect("write file");
        paths.push(path.to_string_lossy().into_owned());
    }

    paths.push(
        dir.join("does_not_exist.txt")
            .to_string_lossy()
            .into_owned(),
    );

    let start = std::time::Instant::now();
    let results = process_all_files(paths).await;
    let elapsed = start.elapsed();

    println!(
        "Processed {} tasks in {:?} (max 4 concurrent):",
        results.len(),
        elapsed
    );

    for (i, r) in results.iter().enumerate() {
        match r {
            Ok(n) => println!("    [{i}] ok      -> {n} lines"),
            Err(e) => println!("    [{i}] error   -> {e}"),
        }
    }

    std::fs::remove_dir_all(&dir).ok();
}

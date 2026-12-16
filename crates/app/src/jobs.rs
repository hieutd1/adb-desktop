use adb_core::*;
use anyhow::{Context, Result, ensure};
use std::process::Stdio;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    sync::{Semaphore, mpsc::Sender},
};
use tokio_util::sync::CancellationToken;
pub fn stamp() -> u128 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_millis()
}
#[derive(Clone)]
pub enum Job {
    Scan,
    Info,
    Packages,
    Files(String),
    Run(Vec<String>),
    Pair(String, String),
    Package(String, String),
    Install(
        PathBuf,
        InstallOptions,
        Arc<BundleTools>,
        Option<Arc<SigningKey>>,
    ),
    Transfer(bool, PathBuf, PathBuf),
    Capture,
    Record(String, String, String),
    Logs(tokio::sync::watch::Receiver<Option<String>>),
    Terminal,
    Copy(PathBuf),
}
pub enum Output {
    Devices(String, Vec<Device>),
    Info(String),
    Rows(Vec<Row>),
    Message(String),
    Picture(PathBuf),
    Terminal(Box<crate::terminal::Session>),
    None,
}
pub enum Event {
    Notice(String),
    Done(u64, Result<Output>),
    Logs(u64, Vec<crate::logcat::Record>),
    Progress(u64, String),
}
#[derive(Clone)]
pub struct Lanes {
    pub apps: Arc<Semaphore>,
    pub files: Arc<Semaphore>,
}
impl Default for Lanes {
    fn default() -> Self {
        Self {
            apps: Arc::new(Semaphore::new(1)),
            files: Arc::new(Semaphore::new(2)),
        }
    }
}
pub struct Work {
    pub adb: Adb,
    pub job: Job,
    pub output: PathBuf,
    pub tx: Sender<Event>,
    pub id: u64,
    pub stop: CancellationToken,
    pub lanes: Lanes,
}
impl Work {
    pub async fn execute(self) {
        let result = if matches!(self.job, Job::Record(..)) {
            self.perform().await
        } else {
            tokio::select! {_ = self.stop.cancelled()=>Err(anyhow::anyhow!("Cancelled")),v=self.perform()=>v}
        };
        let _ = self.tx.send(Event::Done(self.id, result)).await;
    }
    async fn perform(&self) -> Result<Output> {
        let a = &self.adb;
        let id = self.id;
        let progress = |s| {
            let _ = self.tx.try_send(Event::Progress(id, s));
        };
        let _permit = match self.job {
            Job::Install(..) | Job::Package(..) => Some(self.lanes.apps.acquire().await?),
            Job::Transfer(..) => Some(self.lanes.files.acquire().await?),
            _ => None,
        };
        let output = &self.output;
        let msg=match &self.job{
 Job::Scan=>{let version=a.run(&["version"]).await?;let list=devices(&a.run(&["devices","-l"]).await?);return Ok(Output::Devices(version,list))}
 Job::Info=>return Ok(Output::Info(a.shell(r#"echo "$(getprop ro.product.manufacturer)  $(getprop ro.product.model)"
echo "Android $(getprop ro.build.version.release)    ·    API $(getprop ro.build.version.sdk)    ·    $(getprop ro.product.cpu.abi)"
echo "Build    $(getprop ro.build.display.id)"
dumpsys battery | grep -E 'level:|temperature:|powered:' 
grep -E 'MemTotal:|MemAvailable:' /proc/meminfo
df -h /data | tail -1
ip -o -4 addr show wlan0 2>/dev/null || true"#).await?)),
 Job::Packages=>return Ok(Output::Rows(a.packages().await?)),
 Job::Files(p)=>return Ok(Output::Rows(a.files(p).await?)),
 Job::Run(args)=>a.run(&args.iter().map(String::as_str).collect::<Vec<_>>()).await?,
 Job::Pair(addr,code)=>a.pair(addr,code).await?,
 Job::Package(action,name)=>a.package(action,name,output).await?,
 Job::Install(p, options, tools, key) => {
     // Preserve install diagnostics even when Logcat fills the shared UI channel.
     let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
     let install = a.install(p, *options, tools, key.as_deref(), move |line| {
         let _ = tx.send(line);
     });
     let forward = async {
         while let Some(line) = rx.recv().await {
             if self.tx.send(Event::Progress(id, line)).await.is_err() { break; }
         }
     };
     let (result, ()) = tokio::join!(install, forward);
     result?
 },
 Job::Transfer(push,from,to)=>{
 a.transfer(if *push{"push"}else{"pull"},from,to,progress).await?;to.display().to_string()
 }
 Job::Capture=>{
 std::fs::create_dir_all(output)?;let p=output.join(format!("screen-{}.png",stamp()));a.screenshot(&p).await?;return Ok(Output::Picture(p))
 }
 Job::Record(size,rate,time)=>{
 let mut opts=vec![];
 if !size.is_empty(){let (w,h)=size.split_once('x').context("WIDTHxHEIGHT")?;opts.push(format!("--size {}x{}",w.parse::<u32>()?,h.parse::<u32>()?))}
 if !rate.is_empty(){opts.push(format!("--bit-rate {}",rate.parse::<u32>()?))}
 if !time.is_empty(){opts.push(format!("--time-limit {}",time.parse::<u32>()?))}
 std::fs::create_dir_all(output)?;
 let file=format!("record-{}.mp4",stamp());let remote=format!("/sdcard/{file}");let dst=output.join(file);
 progress(remote.clone());a.record(&remote,&dst,&opts,self.stop.clone()).await.with_context(||format!("Check {remote} on {}",a.serial))?;dst.display().to_string()
 }
 Job::Terminal=>{let adb=a.clone();return Ok(Output::Terminal(Box::new(tokio::task::spawn_blocking(move||crate::terminal::Session::open(adb)).await??)))}
 Job::Copy(p)=>{let p=p.clone();tokio::task::spawn_blocking(move||copy_image(&p)).await??;"Copied".into()}
 Job::Logs(package)=>return self.stream_logs(package).await,
 };
        Ok(Output::Message(msg))
    }
}
fn copy_image(path: &Path) -> Result<()> {
    let img = image::open(path)?.into_rgba8();
    arboard::Clipboard::new()?.set_image(arboard::ImageData {
        width: img.width() as usize,
        height: img.height() as usize,
        bytes: img.into_raw().into(),
    })?;
    Ok(())
}

impl Work {
    async fn stream_logs(
        &self,
        package: &tokio::sync::watch::Receiver<Option<String>>,
    ) -> Result<Output> {
        use crate::logcat::{Record, package_map};
        use std::time::Duration;
        let adb = &self.adb;
        let mut child = adb
            .command()
            .args(["logcat", "-v", "threadtime"])
            .stdout(Stdio::piped())
            .spawn()?;
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let mut batch = vec![];
        let mut flush = tokio::time::interval(Duration::from_millis(50));
        let mut refresh = tokio::time::interval(Duration::from_secs(3));
        refresh.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut names = std::collections::HashMap::new();

        loop {
            tokio::select! {
                biased;
                _=refresh.tick()=>{
                    let snapshot=tokio::time::timeout(Duration::from_secs(2),adb.shell("ps -A -o PID,ARGS")).await;
                    names=match snapshot{Ok(Ok(ps))=>package_map(&ps),_=>Default::default()};
                    // Keep all records so changing the selection also filters buffered logs.
                    let selected=package.borrow().clone();
                    if let Some(pkg)=selected {
                        let pids=adb.shell(&format!("pidof {}",quote(&pkg))).await.unwrap_or_default();
                        for pid in pids.split_whitespace(){
                            names.insert(pid.to_owned(),Arc::from(pkg.as_str()));
                        }
                    }
                    continue;
                },
                _=flush.tick(),if !batch.is_empty()=>{},
                line=lines.next_line()=>{
                    let Some(line)=line? else{break};
                    let pid=line.split_whitespace().nth(2).unwrap_or_default();
                    let name=names.get(pid).cloned();
                    batch.push(Record{raw:line.into(),package:name});
                    if batch.len()<512{continue}
                }
            }
            self.tx
                .send(Event::Logs(self.id, std::mem::take(&mut batch)))
                .await
                .map_err(|_| anyhow::anyhow!("Log viewer closed"))?;
        }
        if !batch.is_empty() {
            let _ = self.tx.send(Event::Logs(self.id, batch)).await;
        }
        ensure!(child.wait().await?.success(), "Logcat exited");
        Ok(Output::None)
    }
}

use std::{env,process::Command,time::Instant,io::Write,fs::OpenOptions};
fn main(){
    let mut args:Vec<_> = env::args_os().skip(1).collect();
    let tool = if env::current_exe().unwrap().file_stem().unwrap()=="brlink" {env::var_os("BR_LINK").unwrap()}else{args.remove(0)};
    let t=Instant::now();
    let status=Command::new(&tool).args(&args).status().unwrap();
    let a:Vec<_>=args.iter().map(|x|x.to_string_lossy()).collect();
    let label=if let Some(i)=a.iter().position(|x|x=="--crate-name"){a[i+1].to_string()}else if let Some(o)=a.iter().find(|x|x.to_uppercase().starts_with("/OUT:")){o[5..].to_string()}else{"other".into()};
    let row=format!("{}\t{}\t{:.4}\t{}\n",tool.to_string_lossy(),label,t.elapsed().as_secs_f64()*1000.,status.success());
    OpenOptions::new().create(true).append(true).open(env::var_os("BR_LOG").unwrap()).unwrap().write_all(row.as_bytes()).unwrap();
    std::process::exit(status.code().unwrap_or(1))
}

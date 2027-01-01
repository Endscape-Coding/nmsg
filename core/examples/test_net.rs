use std::time::Duration;
fn main() {
    let t = std::time::Instant::now();
    let s = std::net::TcpStream::connect_timeout(&"109.120.156.26:443".parse().unwrap(), Duration::from_secs(5));
    println!("tcp direct: {:?} in {:?}", s.map(|_| ()), t.elapsed());
    let t = std::time::Instant::now();
    let r = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(8))
        .no_proxy()
        .build().unwrap()
        .get("https://nmsg.duckdns.org/").send();
    println!("reqwest: {:?} in {:?}", r.map(|r| r.status()), t.elapsed());
}

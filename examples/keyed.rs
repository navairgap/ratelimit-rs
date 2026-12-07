use ratelimit_rs::KeyedTokenBucket;
use std::error::Error;
use std::time::Duration;

fn main() -> Result<(), Box<dyn Error>> {
    let limiter = KeyedTokenBucket::<String>::new(
        10,
        2,
        Duration::from_secs(1),
        10_000,
        Duration::from_secs(60),
    )?;

    let client_id = String::from("customer-42");
    if limiter.try_acquire(client_id)? {
        println!("request accepted");
    } else {
        println!("client rate limited");
    }

    Ok(())
}

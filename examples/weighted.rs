use ratelimit_rs::TokenBucket;
use std::error::Error;
use std::time::Duration;

fn main() -> Result<(), Box<dyn Error>> {
    // Allow a burst of 20 cost units and refill 5 units per second.
    let limiter = TokenBucket::new(20, 5, Duration::from_secs(1))?;

    for (operation, cost) in [("health", 1), ("search", 3), ("export", 8)] {
        if limiter.try_acquire_n(cost) {
            println!("{operation}: accepted ({cost} units)");
        } else {
            match limiter.retry_after(cost) {
                Some(wait) => println!("{operation}: limited; retry in {wait:?}"),
                None => println!("{operation}: cost exceeds bucket capacity"),
            }
        }
    }

    Ok(())
}

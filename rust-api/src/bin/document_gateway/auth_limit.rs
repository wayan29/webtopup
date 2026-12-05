use std::{net::IpAddr, time::Duration};

use hmac::{Hmac, Mac};
use sha2::Sha256;
use uuid::Uuid;

const WINDOW: i64 = 900_000;
// Same keys, window, and warm-up marker as server/src/utils/redisRateLimit.ts.
const LIMIT: &str = r#"
local now = tonumber(ARGV[1])
local window = tonumber(ARGV[2])
local block = tonumber(ARGV[5])
-- Inspect the epoch and update the marker in the same operation as admission.
local run_id = string.match(redis.call('INFO', 'server'), '\nrun_id:(%S+)')
if not run_id then return redis.error_reply('Missing Redis run_id') end
if redis.call('GET', KEYS[4]) ~= run_id then
    redis.call('SET', KEYS[3], tostring(now + 900000), 'PX', 900000)
    redis.call('SET', KEYS[4], run_id)
end
local blocked = tonumber(redis.call('GET', KEYS[2]))
if blocked and blocked > now then return blocked end
redis.call('ZREMRANGEBYSCORE', KEYS[1], '-inf', now - window)
local max = tonumber(ARGV[3])
local warmup = tonumber(redis.call('GET', KEYS[3]))
if warmup and warmup > now then max = math.max(1, math.floor(max / 2)) end
if redis.call('ZCARD', KEYS[1]) >= max then
    local until_ms = now + block
    redis.call('SET', KEYS[2], tostring(until_ms), 'PX', block)
    redis.call('PEXPIRE', KEYS[1], block)
    return until_ms
end
redis.call('ZADD', KEYS[1], now, ARGV[4])
redis.call('PEXPIRE', KEYS[1], window)
return 0
"#;

pub(super) struct Limiter {
    client: redis::Client,
    namespace: String,
    timeout: Duration,
}

impl Limiter {
    pub(super) fn new(url: &str, namespace: String, timeout_ms: u64) -> anyhow::Result<Self> {
        let client =
            redis::Client::open(url).map_err(|_| anyhow::anyhow!("Invalid auth Redis URL"))?;
        Ok(Self {
            client,
            namespace,
            timeout: Duration::from_millis(timeout_ms),
        })
    }

    pub(super) async fn check(
        &self,
        route: &str,
        ip: IpAddr,
        email: &str,
        credentials: Option<(&str, &str)>,
        secret: &[u8],
    ) -> anyhow::Result<Option<i64>> {
        let (secondary, global_max, secondary_max) = match credentials {
            Some((refresh, recovery)) => {
                let mut mac =
                    Hmac::<Sha256>::new_from_slice(secret).expect("HMAC supports any key size");
                mac.update(refresh.as_bytes());
                mac.update(b"\0");
                mac.update(recovery.as_bytes());
                let digest = format!("{:x}", mac.finalize().into_bytes());
                (
                    format!("/api/v2{route}:credential:{}", &digest[..32]),
                    300,
                    30,
                )
            }
            None => (
                format!(
                    "/api/v2{route}:{ip}:{}",
                    if email.is_empty() { "anonymous" } else { email }
                ),
                10,
                10,
            ),
        };
        self.check_buckets(
            [
                (format!("/api/v2{route}:{ip}:global"), global_max),
                (secondary, secondary_max),
            ],
            WINDOW,
            WINDOW,
        )
        .await
    }

    pub(super) async fn check_buckets(
        &self,
        buckets: impl IntoIterator<Item = (String, i32)> + Send,
        window: i64,
        block: i64,
    ) -> anyhow::Result<Option<i64>> {
        tokio::time::timeout(self.timeout, async {
            let mut connection = self.client.get_multiplexed_async_connection().await?;
            for (bucket, max) in buckets {
                let now = chrono::Utc::now().timestamp_millis();
                let until: i64 = redis::cmd("EVAL")
                    .arg(LIMIT)
                    .arg(4)
                    .arg(format!("{}:rl:hits:{bucket}", self.namespace))
                    .arg(format!("{}:rl:block:{bucket}", self.namespace))
                    .arg(format!("{}:rl:warmup", self.namespace))
                    .arg(format!("{}:rl:epoch:runid", self.namespace))
                    .arg(now)
                    .arg(window)
                    .arg(max)
                    .arg(Uuid::new_v4().simple().to_string())
                    .arg(block)
                    .query_async(&mut connection)
                    .await?;
                if until > now {
                    return Ok(Some((until - now + 999) / 1000));
                }
            }
            Ok::<_, redis::RedisError>(None)
        })
        .await?
        .map_err(Into::into)
    }
}

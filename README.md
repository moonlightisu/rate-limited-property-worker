# Rate-limited property queue worker in Rust

Run the worker with capped concurrency and steady start rate:

```bash
export INFRAI_API_KEY=your_key
export WORKER_CONCURRENCY=4
export WORKER_RATE_PER_SECOND=2
cargo run --bin queue_worker
```

Infrai serves the queue via one API and a single`INFRAI_API_KEY`; property logic stays in plain Rust. The client is plain HTTP: it reads`{ok, data, error, metadata}`envelope, then backs off on HTTP 429.

From a second terminal, push the bundled emergency maintenance job:

```bash
export INFRAI_API_KEY=your_key
cargo run --bin enqueue_property_job
```

Publisher posts a`maintenance_request`payload for`maint-1042`. Worker logs an observation with`routed to priority dispatch`and acks via`message_id`.

## Worker contract

`src/property_jobs.rs`is a tagged enum for maintenance requests, tenant docs, and inspection reminders. Handlers return a clear decision:

- Completed maintenance goes to standard or priority dispatch, acked.
- Signed tenant doc accepted and acked.
- Unsigned tenant doc held for review, not acked.
- Inspection reminder stores due date, then acked.

`src/infrai_queue.rs`wraps`queue.create`,`queue.publish`,`queue.consume`,`queue.ack`in a thin boundary. Writes include an idempotency key. Each request sets`POST`. API errors keep HTTP status and full body in the`QueueError`enum.

Binary launches at most`WORKER_RATE_PER_SECOND`jobs/sec, with`WORKER_CONCURRENCY`concurrent handlers max. Visibility timeout is 60s; keep it above your longest handler. The one gotcha: a shorter window lets a slow job be redelivered to another consumer before the first finishes.

## Verify the decision

Run the offline test, no API key needed:

```bash
cargo test --offline
```

It feeds one emergency maintenance request and one unsigned tenant doc. Asserts maintenance acked, review doc left unacked.

## License

MIT

## Setting up for real use: Rate Limited Property Worker

Happy path shown above. For production, note the following for Rate Limited Property Worker.

**Account & key**

**Rate Limited Property Worker:** One key from the [Infrai console](https://infrai.cc) (Google/GitHub sign-in, **$2 sign-up credit**) covers every capability under one wallet and one bill. Account, credit and limits:https://docs.infrai.cc.

**Rate Limited Property Worker: Scheduled / background work**
- **Rate Limited Property Worker:** Server-side jobs keep running and **consuming credit** — monitor`GET /v1/account/usage`and set an auto-recharge threshold.
- **Rate Limited Property Worker:** Make handlers idempotent and use the queue's ack/retry so a redelivery doesn't double-process.
use std::{
    sync::{mpsc, Arc, Barrier},
    thread,
    time::Duration,
};
use tracing::Dispatch;
use tracing_mock::subscriber;

#[test]
fn concurrent_new_span_and_record_do_not_deadlock() {
    let (done_tx, done_rx) = mpsc::channel();
    thread::spawn(move || {
        let dispatch = Dispatch::new(subscriber::mock().run());
        let barrier = Arc::new(Barrier::new(2));

        let d1 = dispatch.clone();
        let b1 = barrier.clone();
        let t1 = thread::spawn(move || {
            tracing::dispatcher::with_default(&d1, || {
                b1.wait();
                for _ in 0..2_000 {
                    let _span = tracing::info_span!("t1");
                }
            });
        });

        let d2 = dispatch.clone();
        let b2 = barrier.clone();
        let t2 = thread::spawn(move || {
            tracing::dispatcher::with_default(&d2, || {
                let span = tracing::info_span!("t2", k = tracing::field::Empty);
                b2.wait();
                for i in 0..2_000 {
                    span.record("k", i);
                }
            });
        });

        t1.join().unwrap();
        t2.join().unwrap();
        let _ = done_tx.send(());
    });

    done_rx
        .recv_timeout(Duration::from_secs(10))
        .expect("MockSubscriber deadlocked under concurrent new_span and record");
}

#[test]
fn concurrent_enter_exit_and_current_span_do_not_deadlock() {
    let (done_tx, done_rx) = mpsc::channel();
    thread::spawn(move || {
        let dispatch = Dispatch::new(subscriber::mock().run());
        let barrier = Arc::new(Barrier::new(2));

        let d1 = dispatch.clone();
        let b1 = barrier.clone();
        let t1 = thread::spawn(move || {
            tracing::dispatcher::with_default(&d1, || {
                let span = tracing::info_span!("enter_exit");
                b1.wait();
                for _ in 0..2_000 {
                    span.in_scope(|| {});
                }
            });
        });

        let d2 = dispatch.clone();
        let b2 = barrier.clone();
        let t2 = thread::spawn(move || {
            b2.wait();
            for _ in 0..2_000 {
                let _ = d2.current_span();
            }
        });

        t1.join().unwrap();
        t2.join().unwrap();
        let _ = done_tx.send(());
    });

    done_rx
        .recv_timeout(Duration::from_secs(10))
        .expect("MockSubscriber deadlocked under concurrent enter/exit and current_span");
}

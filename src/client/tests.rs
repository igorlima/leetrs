use super::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[tokio::test]
async fn test_poll_check_times_out_when_pending() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        loop {
            if let Ok((mut socket, _)) = listener.accept().await {
                let mut buf = [0u8; 1024];
                let _ = socket.read(&mut buf).await;
                let body = r#"{"state":"PENDING"}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = socket.write_all(resp.as_bytes()).await;
            }
        }
    });

    let creds = LeetCodeCredentials {
        session_cookie: "test".to_string(),
        csrf_token: "test".to_string(),
    };
    let client = LeetCodeClient::new(creds).unwrap();
    let url = format!("http://{}/check", addr);

    let res: Result<crate::models::SubmissionCheckResult> =
        client.poll_check_internal(&url, 3, 10).await;

    assert!(res.is_err());
    let err = res.unwrap_err().to_string();
    assert!(err.contains("Timed out after 3 attempts"));
}

#[tokio::test]
async fn test_poll_check_fails_fast_on_terminal_failure() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        if let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 1024];
            let _ = socket.read(&mut buf).await;
            let body = r#"{"state":"FAILURE"}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        }
    });

    let creds = LeetCodeCredentials {
        session_cookie: "test".to_string(),
        csrf_token: "test".to_string(),
    };
    let client = LeetCodeClient::new(creds).unwrap();
    let url = format!("http://{}/check", addr);

    let res: Result<crate::models::SubmissionCheckResult> =
        client.poll_check_internal(&url, 5, 10).await;

    assert!(res.is_err());
    let err = res.unwrap_err().to_string();
    assert!(err.contains("Submission judging failed with state: FAILURE"));
}

#[tokio::test]
async fn test_poll_check_succeeds_when_eventually_success() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        let mut count = 0;
        while let Ok((mut socket, _)) = listener.accept().await {
            count += 1;
            let mut buf = [0u8; 1024];
            let _ = socket.read(&mut buf).await;
            let body = if count == 1 {
                r#"{"state":"STARTED"}"#
            } else {
                r#"{"state":"SUCCESS","status_msg":"Accepted"}"#
            };
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = socket.write_all(resp.as_bytes()).await;
            if count >= 2 {
                break;
            }
        }
    });

    let creds = LeetCodeCredentials {
        session_cookie: "test".to_string(),
        csrf_token: "test".to_string(),
    };
    let client = LeetCodeClient::new(creds).unwrap();
    let url = format!("http://{}/check", addr);

    let res: Result<crate::models::SubmissionCheckResult> =
        client.poll_check_internal(&url, 5, 10).await;

    assert!(res.is_ok());
    let result = res.unwrap();
    assert_eq!(result.state, "SUCCESS");
    assert_eq!(result.status_msg.as_deref(), Some("Accepted"));
}

#[test]
fn test_problem_list_response_deserialization() {
    let json_data = r#"{
        "user_name": "test_user",
        "num_solved": 5,
        "stat_status_pairs": [
            {
                "stat": {
                    "question_id": 100,
                    "frontend_question_id": 1,
                    "question__title": "Two Sum",
                    "question__title_slug": "two-sum",
                    "total_acs": 500,
                    "total_submitted": 1000,
                    "question__hide": false
                },
                "status": "ac",
                "difficulty": { "level": 1 },
                "paid_only": false,
                "frequency": 0
            },
            {
                "stat": {
                    "question_id": 101,
                    "frontend_question_id": 2,
                    "question__title": "Add Two Numbers",
                    "question__title_slug": "add-two-numbers",
                    "total_acs": 200,
                    "total_submitted": 500
                },
                "status": null,
                "difficulty": { "level": 2 },
                "paid_only": true
            }
        ]
    }"#;

    let parsed: ProblemListResponse = serde_json::from_str(json_data).unwrap();
    let pairs = parsed.stat_status_pairs.expect("stat_status_pairs present");
    assert_eq!(pairs.len(), 2);

    let p1 = &pairs[0];
    let s1 = p1.stat.as_ref().unwrap();
    assert_eq!(s1.question_id, Some(100));
    assert_eq!(s1.frontend_question_id, Some(1));
    assert_eq!(s1.question_title.as_deref(), Some("Two Sum"));
    assert_eq!(s1.question_title_slug.as_deref(), Some("two-sum"));
    assert_eq!(s1.total_acs, Some(500));
    assert_eq!(s1.total_submitted, Some(1000));
    assert_eq!(p1.status.as_deref(), Some("ac"));
    assert_eq!(p1.difficulty.as_ref().unwrap().level, Some(1));
    assert_eq!(p1.paid_only, Some(false));

    let p2 = &pairs[1];
    let s2 = p2.stat.as_ref().unwrap();
    assert_eq!(s2.question_id, Some(101));
    assert_eq!(s2.frontend_question_id, Some(2));
    assert_eq!(p2.status, None);
    assert_eq!(p2.difficulty.as_ref().unwrap().level, Some(2));
    assert_eq!(p2.paid_only, Some(true));
}

#[tokio::test]
async fn test_client_get_problem_list_and_slug_by_id_from_url() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 1024];
            let _ = socket.read(&mut buf).await;
            let body = r#"{
                "stat_status_pairs": [
                    {
                        "stat": {
                            "question_id": 100,
                            "frontend_question_id": 1,
                            "question__title": "Two Sum",
                            "question__title_slug": "two-sum",
                            "total_acs": 500,
                            "total_submitted": 1000
                        },
                        "status": "ac",
                        "difficulty": { "level": 1 },
                        "paid_only": false
                    },
                    {
                        "stat": {
                            "question_id": 101,
                            "frontend_question_id": 2,
                            "question__title": "Missing Slug Problem",
                            "question__title_slug": null,
                            "total_acs": 50,
                            "total_submitted": 100
                        },
                        "status": null,
                        "difficulty": { "level": 1 },
                        "paid_only": false
                    },
                    {
                        "stat": {
                            "question_id": 102,
                            "frontend_question_id": 3,
                            "question__title": "Empty Slug Problem",
                            "question__title_slug": "",
                            "total_acs": 50,
                            "total_submitted": 100
                        },
                        "status": null,
                        "difficulty": { "level": 1 },
                        "paid_only": false
                    }
                ]
            }"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        }
    });

    let creds = LeetCodeCredentials {
        session_cookie: "test".to_string(),
        csrf_token: "test".to_string(),
    };
    let client = LeetCodeClient::new(creds).unwrap();
    let url = format!("http://{}/api/problems/all/", addr);

    let (problems, id_map) = client.get_problem_list_from_url(&url).await.unwrap();
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].id, 1);
    assert_eq!(problems[0].title, "Two Sum");
    assert_eq!(problems[0].slug, "two-sum");
    assert_eq!(id_map.get(&100), Some(&1));
    assert_eq!(id_map.get(&101), None);
    assert_eq!(id_map.get(&102), None);

    let slug = client.get_slug_by_id_from_url(1, &url).await.unwrap();
    assert_eq!(slug, "two-sum");

    let empty_slug_err = client.get_slug_by_id_from_url(3, &url).await;
    assert!(empty_slug_err.is_err());

    let err = client.get_slug_by_id_from_url(999, &url).await;
    assert!(err.is_err());
}

//! The signed URL a bug report is uploaded to.

use aws_sdk_s3::Client;
use aws_sdk_s3::config::{BehaviorVersion, Credentials, Region};
use game_aws::bugs::S3BugReports;
use game_core::services::bugs::BugReports;

#[tokio::test]
async fn the_url_is_for_one_file_of_one_size() {
    let config = aws_sdk_s3::Config::builder()
        .behavior_version(BehaviorVersion::latest())
        .region(Region::new("ap-southeast-2"))
        .credentials_provider(Credentials::new("id", "secret", None, None, "test"))
        .build();
    let bugs = S3BugReports::new(Client::from_conf(config), "the-bucket".into());
    let url = bugs.upload_url("report.json", 1234).await.unwrap();

    let start = "https://the-bucket.s3.ap-southeast-2.amazonaws.com/report.json?";
    assert!(url.starts_with(start), "{url}");
    assert!(url.contains("X-Amz-Expires=300"), "{url}");
    // The browser sends these two itself. It wouldn't know to send any other, and S3 would refuse it.
    assert!(
        url.contains("X-Amz-SignedHeaders=content-length%3Bhost&"),
        "{url}"
    );
    assert!(!url.to_lowercase().contains("checksum"), "{url}");
}

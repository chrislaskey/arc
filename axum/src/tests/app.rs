//! The app's routes: posts, comments, files, communities, the current user and community, and the sync.

use app_core::data::app_feeds_viewed::Feed;
use app_core::updates::Update;

use super::*;

/// `test_router`, with one post of Alice's, as the API shows it.
pub(super) async fn test_router_with_a_post() -> (TestRouter, Value) {
    let router = test_router().await;
    let alice = app_core::app::users::get_by_token(&router.deployment, &router.token)
        .await
        .expect("alice");
    let (_, communities) = get(&router, "/api/communities?limit=500").await;
    let community_id = communities["rows"][0]["community"]["id"]
        .as_str()
        .and_then(|id| id.parse().ok())
        .expect("a community of alice's");
    let post = app_core::app::posts::create(
        &router.deployment,
        &alice,
        "the first post",
        &[community_id],
    )
    .await
    .expect("a post");
    let post = app_core::app::posts::get(&router.deployment, &alice, post.id)
        .await
        .expect("the post");
    (router, serde_json::to_value(post).expect("json"))
}

#[tokio::test]
async fn posts_list_as_json() {
    let (router, post) = test_router_with_a_post().await;
    let community_id = post["communities"][0]["id"].as_str().unwrap();
    let (status, body) = get(&router, &format!("/api/posts?community_id={community_id}")).await;
    assert_eq!(status, StatusCode::OK);
    let id = post["post"]["id"].clone();
    assert_eq!(
        body,
        json!({ "rows": [post], "permitted_ids": { "update": [id], "delete": [id] } }),
        "her own, which she may edit and delete"
    );
    assert_eq!(post["owner"]["name"], json!("alice"));
    assert_eq!(
        post["owner"]["email"],
        Value::Null,
        "an email is the account's"
    );
    assert_eq!(
        post["communities"][0]["name"],
        json!("Personal"),
        "her sign-up's community"
    );
}

#[tokio::test]
async fn current_user_is_the_tokens_user_and_nobody_without_one() {
    let router = test_router().await;
    let (status, body) = get(&router, "/api/users/current").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["email"], json!("alice@example.com"));

    let (status, body) = send_as(
        &router.router,
        None,
        Method::GET,
        "/api/users/current",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body, json!({ "error": "Sign in first" }));
    let (status, _) = send_as(&router.router, None, Method::GET, "/api/posts", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn avatars_upload_then_update_with_field_errors_as_json() {
    let router = test_router().await;
    let wrong = json!({ "content_type": "text/html", "size": 0 });
    let (status, body) = send(
        &router,
        Method::POST,
        "/api/users/current/avatar/uploads",
        Some(wrong),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        body["errors"],
        json!({
            "content_type": ["must be a PNG, JPEG, GIF or WebP picture"],
            "size": ["is empty"],
        })
    );

    let png = b"\x89PNG\r\n\x1a\nthe rest".to_vec();
    let picked = json!({ "content_type": "image/png", "size": png.len() });
    let (status, upload) = send(
        &router,
        Method::POST,
        "/api/users/current/avatar/uploads",
        Some(picked),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let key = upload["key"].as_str().expect("a key").to_string();
    assert_eq!(upload["content_type"], json!("image/png"));

    router.storage.put(&key, png).await.expect("the upload");
    let (status, user) = send(
        &router,
        Method::PUT,
        "/api/users/current/avatar",
        Some(json!({ "key": key })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(user["avatar_url"], json!(format!("memory:///{key}")));
    let (_, me) = get(&router, "/api/users/current").await;
    assert_eq!(me["avatar_url"], user["avatar_url"]);
}

#[tokio::test]
async fn posts_create_refuses_a_body_over_the_maximum_length() {
    let router = test_router().await;
    let too_long = "a".repeat(app_core::data::app_posts::MAX_BODY_LENGTH + 1);
    let (status, body) = send(
        &router,
        Method::POST,
        "/api/posts",
        Some(json!({ "body": too_long, "community_ids": [] })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        body,
        json!({ "error": "a post has 10000 characters at most" })
    );
}

#[tokio::test]
async fn communities_create_join_leave_and_a_post_in_one() {
    let router = test_router().await;
    let (status, community) = send(
        &router,
        Method::POST,
        "/api/communities",
        Some(json!({ "name": "Gardening" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let community_id = community["id"].as_str().unwrap().to_string();

    let (status, listed) = get(&router, "/api/communities?limit=500").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(listed["rows"][0]["community"], community);
    assert_eq!(listed["rows"][0]["membership"]["role"], json!("admin"));
    assert!(
        listed["permitted_ids"]["update"]
            .as_array()
            .unwrap()
            .contains(&community["id"]),
        "its admin renames it"
    );

    let (status, created) = send(
        &router,
        Method::POST,
        "/api/posts",
        Some(json!({ "body": "roses", "community_ids": [community_id] })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let (_, shown) = get(
        &router,
        &format!("/api/posts/{}", created["id"].as_str().unwrap()),
    )
    .await;
    assert_eq!(shown["row"]["communities"][0]["name"], json!("Gardening"));

    let path = format!("/api/communities/{community_id}/membership");
    let (status, _) = send(&router, Method::DELETE, &path, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, listed) = get(&router, "/api/communities?limit=500").await;
    assert_eq!(listed["rows"][0]["membership"], Value::Null);
    let (status, _) = get(
        &router,
        &format!("/api/posts/{}", created["id"].as_str().unwrap()),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "left with the member, so in none of hers"
    );

    let (status, membership) = send(&router, Method::POST, &path, None).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(membership["community_id"], json!(community_id));
    let (_, shown) = get(
        &router,
        &format!("/api/posts/{}", created["id"].as_str().unwrap()),
    )
    .await;
    assert_eq!(shown["row"]["communities"][0]["name"], json!("Gardening"));

    let (status, _) = send(
        &router,
        Method::POST,
        "/api/sync/backfill",
        Some(json!({ "grant": { "kind": "membership", "community_id": community_id } })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = send(
        &router,
        Method::POST,
        "/api/sync/backfill",
        Some(json!({ "grant": { "kind": "membership", "community_id": MISSING_ID } })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn current_community_settles_on_the_first_and_keeps_a_choice_in_its_cookie() {
    let router = test_router().await;
    let token = Some(router.token.as_str());
    let (status, _, personal) = send_with(
        &router.router,
        token,
        None,
        Method::GET,
        "/api/communities/current",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(personal["name"], json!("Personal"), "her sign-up's");

    let (_, weeding) = send(
        &router,
        Method::POST,
        "/api/communities",
        Some(json!({ "name": "Weeding" })),
    )
    .await;
    let (_, baking) = send(
        &router,
        Method::POST,
        "/api/communities",
        Some(json!({ "name": "Baking" })),
    )
    .await;
    let (_, headers, first) = send_with(
        &router.router,
        token,
        None,
        Method::GET,
        "/api/communities/current",
        None,
    )
    .await;
    assert_eq!(first, baking, "the first by name");
    let set = headers[header::SET_COOKIE].to_str().unwrap();
    assert!(set.starts_with(&format!(
        "current_community_id={}",
        baking["id"].as_str().unwrap()
    )));

    let (status, headers, chosen) = send_with(
        &router.router,
        token,
        None,
        Method::PUT,
        "/api/communities/current",
        Some(json!({ "community_id": weeding["id"] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(chosen, weeding);
    let cookie = headers[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let (_, headers, kept) = send_with(
        &router.router,
        token,
        Some(&cookie),
        Method::GET,
        "/api/communities/current",
        None,
    )
    .await;
    assert_eq!(kept, weeding);
    assert!(
        headers.get(header::SET_COOKIE).is_none(),
        "nothing to store"
    );

    let (status, _, _) = send_with(
        &router.router,
        token,
        None,
        Method::PUT,
        "/api/communities/current",
        Some(json!({ "community_id": MISSING_ID })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn communities_show_update_and_delete() {
    let router = test_router().await;
    let (_, community) = send(
        &router,
        Method::POST,
        "/api/communities",
        Some(json!({ "name": "Gardening" })),
    )
    .await;
    let path = format!("/api/communities/{}", community["id"].as_str().unwrap());

    let (status, shown) = get(&router, &path).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(shown["row"]["community"], community);
    assert_eq!(shown["row"]["membership"]["role"], json!("admin"));
    assert_eq!(
        shown["permitted_ids"],
        json!({
            "update": [community["id"]],
            "delete": [community["id"]],
            "invite": [community["id"]],
            "join_requests_list": [community["id"]],
            "join_requests_update": [community["id"]],
        })
    );

    let (status, updated) = send(
        &router,
        Method::PUT,
        &path,
        Some(json!({ "name": "Weeding" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["name"], json!("Weeding"));
    let (status, body) = send(&router, Method::PUT, &path, Some(json!({ "name": " " }))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["errors"], json!({ "name": ["is blank"] }));

    let (status, body) = send(
        &router,
        Method::PUT,
        &format!("{path}/settings"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["settings"],
        json!({
            "reactions_emojis": null,
            "reactions_file_ids": [],
            "projects_repository_directories": [],
            "projects_artifacts_directory": null,
            "prompt_presets": null
        }),
        "each key with its default"
    );
    let (status, body) = send(
        &router,
        Method::PUT,
        &format!("{path}/settings"),
        Some(json!({ "nope": true })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["errors"], json!({ "settings": ["has no key nope"] }));

    let (status, _) = send(&router, Method::DELETE, &path, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = get(&router, &path).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, listed) = get(&router, "/api/communities?limit=500").await;
    assert_eq!(
        listed["rows"].as_array().unwrap().len(),
        1,
        "her sign-up's is left"
    );
    assert_eq!(listed["rows"][0]["community"]["name"], json!("Personal"));
    let (status, _) = get(&router, &format!("/api/communities/{MISSING_ID}")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn memberships_update_keeps_the_last_admin_and_refuses_an_unknown_role() {
    let router = test_router().await;
    let (_, community) = send(
        &router,
        Method::POST,
        "/api/communities",
        Some(json!({ "name": "Gardening" })),
    )
    .await;
    let (_, shown) = get(
        &router,
        &format!("/api/communities/{}", community["id"].as_str().unwrap()),
    )
    .await;
    let path = format!(
        "/api/memberships/{}",
        shown["row"]["membership"]["id"].as_str().unwrap()
    );

    let (status, body) = send(
        &router,
        Method::PUT,
        &path,
        Some(json!({ "role": "member" })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        body,
        json!({ "error": "The community needs another admin first" })
    );
    let (status, _) = send(
        &router,
        Method::PUT,
        &path,
        Some(json!({ "role": "owner" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, kept) = send(
        &router,
        Method::PUT,
        &path,
        Some(json!({ "role": "admin" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(kept["role"], json!("admin"));
}

#[tokio::test]
async fn posts_communities_delete_takes_the_post_out_of_the_community() {
    let router = test_router().await;
    let (_, communities) = get(&router, "/api/communities?limit=500").await;
    let community_id = communities["rows"][0]["community"]["id"].clone();
    let (_, created) = send(
        &router,
        Method::POST,
        "/api/posts",
        Some(json!({ "body": "roses", "community_ids": [community_id] })),
    )
    .await;
    let post_id = created["id"].as_str().unwrap();
    let path = format!(
        "/api/posts/{post_id}/communities/{}",
        community_id.as_str().unwrap()
    );

    let (status, _) = send(&router, Method::DELETE, &path, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = get(&router, &format!("/api/posts/{post_id}")).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "in none of hers");
    let (status, _) = send(&router, Method::DELETE, &path, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "out already");
}

#[tokio::test]
async fn posts_get_as_json() {
    let (router, post) = test_router_with_a_post().await;
    let (status, body) = get(
        &router,
        &format!("/api/posts/{}", post["post"]["id"].as_str().unwrap()),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["row"], post);
    assert_eq!(body["permitted_ids"]["delete"][0], post["post"]["id"]);
}

#[tokio::test]
async fn posts_get_missing_is_404() {
    let router = test_router().await;
    let (status, body) = get(&router, &format!("/api/posts/{MISSING_ID}")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        body,
        json!({ "error": format!("post {MISSING_ID} not found") })
    );
}

#[tokio::test]
async fn posts_get_rejects_an_id_that_is_not_a_uuid() {
    let router = test_router().await;
    let (status, _) = get(&router, "/api/posts/not-a-uuid").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn posts_create() {
    let router = test_router().await;
    let (status, body) = send(
        &router,
        Method::POST,
        "/api/posts",
        Some(json!({ "body": "a new post" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body, json!({ "error": "a post needs a community" }));

    let (_, communities) = get(&router, "/api/communities?limit=500").await;
    let community_id = communities["rows"][0]["community"]["id"].clone();
    let (status, created) = send(
        &router,
        Method::POST,
        "/api/posts",
        Some(json!({ "body": "a new post", "community_ids": [community_id] })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(created["body"], json!("a new post"));

    let listed_path = format!("/api/posts?community_id={}", community_id.as_str().unwrap());
    let (_, posts) = get(&router, &listed_path).await;
    assert_eq!(posts["rows"][0]["post"], created);
    let (status, _) = get(&router, "/api/posts").await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "a list names its community"
    );
}

#[tokio::test]
async fn posts_create_refuses_blank() {
    let router = test_router().await;
    let (status, body) = send(
        &router,
        Method::POST,
        "/api/posts",
        Some(json!({ "body": "   " })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body, json!({ "error": "a post needs some text" }));
}

#[tokio::test]
async fn posts_update() {
    let (router, post) = test_router_with_a_post().await;
    let path = format!("/api/posts/{}", post["post"]["id"].as_str().unwrap());
    let community_id = post["communities"][0]["id"].clone();
    let (status, updated) = send(
        &router,
        Method::PUT,
        &path,
        Some(json!({ "body": "edited", "community_ids": [community_id] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["body"], json!("edited"));
    assert_eq!(updated["inserted_at"], post["post"]["inserted_at"]);

    let (_, read) = get(&router, &path).await;
    assert_eq!(read["row"]["post"], updated);
}

#[tokio::test]
async fn posts_delete() {
    let (router, post) = test_router_with_a_post().await;
    let path = format!("/api/posts/{}", post["post"]["id"].as_str().unwrap());
    let (status, _) = send(&router, Method::DELETE, &path, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _) = get(&router, &path).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = send(&router, Method::DELETE, &path, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn comments_create_list_update_and_delete() {
    let router = test_router().await;
    let alice = app_core::app::users::get_by_token(&router.deployment, &router.token)
        .await
        .expect("alice");
    let (_, communities) = get(&router, "/api/communities?limit=500").await;
    let community_id = communities["rows"][0]["community"]["id"].clone();
    let community = community_id.as_str().unwrap().parse().expect("an id");
    let garden = app_core::app::communities::create(
        &router.deployment,
        &alice,
        &app_core::app::communities::CommunityNew::public_open("Garden"),
    )
    .await
    .expect("a community");
    let post =
        app_core::app::posts::create(&router.deployment, &alice, "roses", &[community, garden.id])
            .await
            .expect("a post");
    let comments_path = format!("/api/posts/{}/comments", post.id);
    let (status, created) = send(
        &router,
        Method::POST,
        &comments_path,
        Some(json!({ "community_id": community_id, "body": "a comment" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(created["body"], json!("a comment"));

    let listed_path = format!("{comments_path}?community_id={community}");
    let (status, listed) = get(&router, &listed_path).await;
    assert_eq!(status, StatusCode::OK);
    let (_, in_garden) = get(
        &router,
        &format!("{comments_path}?community_id={}", garden.id),
    )
    .await;
    assert_eq!(in_garden["rows"], json!([]), "only the community's");
    assert_eq!(listed["rows"][0]["comment"], created);
    assert_eq!(listed["rows"][0]["owner"]["name"], json!("alice"));
    assert_eq!(listed["permitted_ids"]["delete"][0], created["id"]);

    let path = format!("/api/comments/{}", created["id"].as_str().unwrap());
    let (status, updated) = send(
        &router,
        Method::PUT,
        &path,
        Some(json!({ "body": "edited" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["version"], json!(2));

    let (status, _) = send(&router, Method::DELETE, &path, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = get(&router, &path).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = get(
        &router,
        &format!("/api/posts/{MISSING_ID}/comments?community_id={community}"),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn posts_reactions_create_list_count_and_delete() {
    let router = test_router().await;
    let alice = app_core::app::users::get_by_token(&router.deployment, &router.token)
        .await
        .expect("alice");
    let (_, communities) = get(&router, "/api/communities?limit=500").await;
    let community_id = communities["rows"][0]["community"]["id"].clone();
    let community = community_id.as_str().unwrap().parse().expect("an id");
    let garden = app_core::app::communities::create(
        &router.deployment,
        &alice,
        &app_core::app::communities::CommunityNew::public_open("Garden"),
    )
    .await
    .expect("a community");
    let post =
        app_core::app::posts::create(&router.deployment, &alice, "roses", &[community, garden.id])
            .await
            .expect("a post");
    let reactions_path = format!("/api/posts/{}/reactions", post.id);
    let listed_path = format!("{reactions_path}?community_id={community}");

    let (status, created) = send(
        &router,
        Method::POST,
        &reactions_path,
        Some(json!({ "community_id": community_id, "reaction": { "emoji": "❤" } })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(created["emoji"], json!("❤️"));
    let (status, _) = send(
        &router,
        Method::POST,
        &reactions_path,
        Some(json!({ "community_id": community_id, "reaction": { "emoji": "nice" } })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, _) = send(
        &router,
        Method::POST,
        &reactions_path,
        Some(json!({ "community_id": garden.id, "reaction": { "emoji": "🔥" } })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, listed) = get(&router, &listed_path).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        listed["counts"],
        json!([{ "emoji": "❤️", "file_id": null, "count": 1, "mine": created["id"] }]),
        "only the community's"
    );
    assert_eq!(listed["rows"].as_array().map(Vec::len), Some(1));
    assert_eq!(listed["rows"][0]["user"]["name"], json!("alice"));
    assert_eq!(listed["permitted_ids"]["delete"][0], created["id"]);
    let (_, shown) = get(&router, &format!("/api/posts/{}", post.id)).await;
    let in_community = shown["row"]["reactions"]
        .as_array()
        .expect("counts in each community")
        .iter()
        .find(|counted| counted["community_id"] == community_id)
        .expect("the community's counts");
    assert_eq!(in_community["counts"], listed["counts"]);
    assert_eq!(shown["row"]["reactions"].as_array().map(Vec::len), Some(2));

    let path = format!("{reactions_path}/{}", created["id"].as_str().unwrap());
    let (status, _) = send(&router, Method::DELETE, &path, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, listed) = get(&router, &listed_path).await;
    assert_eq!(listed["counts"], json!([]));
    let (status, _) = send(&router, Method::DELETE, &path, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn files_reactions_create_list_and_delete() {
    let router = test_router().await;
    let alice = app_core::app::users::get_by_token(&router.deployment, &router.token)
        .await
        .expect("alice");
    let (_, communities) = get(&router, "/api/communities?limit=500").await;
    let community_id = communities["rows"][0]["community"]["id"].clone();
    let new = app_core::app::files::FileNew {
        id: uuid::Uuid::now_v7(),
        name: "notes.txt".to_string(),
        content_type: "text/plain".to_string(),
        size: 0,
        sha256: String::new(),
        content: Some("roses".to_string()),
        community_ids: vec![community_id.as_str().unwrap().parse().expect("an id")],
    };
    let file = app_core::app::files::create(&router.deployment, &alice, &new)
        .await
        .expect("a file");
    let reactions_path = format!("/api/files/{}/reactions", file.id);
    let listed_path = format!(
        "{reactions_path}?community_id={}",
        community_id.as_str().unwrap()
    );

    let (status, created) = send(
        &router,
        Method::POST,
        &reactions_path,
        Some(json!({ "community_id": community_id, "reaction": { "emoji": "🔥" } })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(created["file_id"], json!(file.id));
    let (status, listed) = get(&router, &listed_path).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(listed["counts"][0]["count"], json!(1));
    assert_eq!(listed["permitted_ids"]["delete"][0], created["id"]);

    let path = format!("{reactions_path}/{}", created["id"].as_str().unwrap());
    let (status, _) = send(&router, Method::DELETE, &path, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, listed) = get(&router, &listed_path).await;
    assert_eq!(listed["counts"], json!([]));
}

#[tokio::test]
async fn files_upload_create_show_rename_and_delete() {
    let router = test_router().await;
    let bytes = b"some notes".to_vec();
    let sha256 = app_core::helpers::sha256::hex(&bytes);
    let picked = json!({ "content_type": "text/plain", "size": bytes.len(), "sha256": sha256 });
    let (status, upload) = send(&router, Method::POST, "/api/files/uploads", Some(picked)).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(upload["uploaded"], json!(false));
    let id = upload["id"].as_str().expect("an id").to_string();
    let (_, communities) = get(&router, "/api/communities?limit=500").await;
    let community_id = communities["rows"][0]["community"]["id"].clone();
    let new = json!({
        "id": id,
        "name": "notes.txt",
        "content_type": "text/plain",
        "size": bytes.len(),
        "sha256": sha256,
        "community_ids": [community_id],
    });

    let (status, body) = send(&router, Method::POST, "/api/files", Some(new.clone())).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"], json!("the file did not arrive; try again"));

    let (_, me) = get(&router, "/api/users/current").await;
    let key = format!("files/{}/{id}", me["id"].as_str().expect("an id"));
    router.storage.put(&key, bytes).await.expect("the upload");
    let (status, file) = send(&router, Method::POST, "/api/files", Some(new)).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(file["name"], json!("notes.txt"));

    let files_path = format!("/api/files?community_id={}", community_id.as_str().unwrap());
    let (status, found) = get(&router, &format!("{files_path}&name=NOTES&limit=10")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(found["total"], json!(1));
    assert_eq!(found["rows"][0]["file"], file);
    assert_eq!(found["rows"][0]["state"], json!("synced"));
    assert_eq!(found["rows"][0]["communities"][0]["id"], community_id);
    let (_, found) = get(&router, &format!("{files_path}&name=other&limit=10")).await;
    assert_eq!(found["total"], json!(0));
    let (_, found) = get(
        &router,
        &format!("{files_path}&content_types=image/png,text/plain&limit=10"),
    )
    .await;
    assert_eq!(found["total"], json!(1));
    let (_, found) = get(
        &router,
        &format!("{files_path}&content_types=image/png&limit=10"),
    )
    .await;
    assert_eq!(found["total"], json!(0));
    let (status, _) = get(&router, &format!("{files_path}&limit=501")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let other = app_core::helpers::sha256::hex(b"other");
    let checked = json!({ "sha256s": [other, sha256] });
    let (status, same) = send(
        &router,
        Method::POST,
        "/api/files/duplicates",
        Some(checked),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(same.as_array().expect("a list").len(), 1);
    assert_eq!(same[0]["file"], file);
    let checked = json!({ "sha256s": ["nope"] });
    let (status, _) = send(
        &router,
        Method::POST,
        "/api/files/duplicates",
        Some(checked),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let path = format!("/api/files/{id}");
    let (status, headers, _) = send_with(
        &router.router,
        Some(&router.token),
        None,
        Method::GET,
        &format!("{path}/content"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FOUND);
    assert_eq!(headers[header::LOCATION], format!("memory:///{key}"));
    assert_eq!(headers[header::CACHE_CONTROL], "private, max-age=3300");

    let (status, synced) = send(
        &router,
        Method::POST,
        "/api/sync/bytes/app_files/uploads",
        Some(json!({ "id": id, "content_type": "text/plain", "size": 10, "sha256": sha256 })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(synced["uploaded"], json!(true));
    let (status, headers, _) = send_with(
        &router.router,
        Some(&router.token),
        None,
        Method::GET,
        &format!("/api/sync/bytes/app_files/{id}/content"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FOUND);
    assert_eq!(headers[header::LOCATION], format!("memory:///{key}"));
    assert_eq!(headers[header::CACHE_CONTROL], "private, max-age=3300");

    let renamed = json!({ "name": "renamed.txt", "community_ids": [community_id] });
    let (status, file) = send(&router, Method::PUT, &path, Some(renamed)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(file["name"], json!("renamed.txt"));
    let blank = json!({ "name": " ", "community_ids": [community_id] });
    let (status, body) = send(&router, Method::PUT, &path, Some(blank)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["errors"], json!({ "name": ["is blank"] }));

    let (status, _) = send(&router, Method::DELETE, &path, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = get(&router, &path).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = get(&router, &format!("{path}/content")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn files_create_with_content_answers_it_from_both_content_routes() {
    let router = test_router().await;
    let (_, communities) = get(&router, "/api/communities?limit=500").await;
    let community_id = communities["rows"][0]["community"]["id"].clone();
    let new = json!({
        "id": "01900000-0000-7000-8000-0000000000e1",
        "name": "smile",
        "content_type": "image/svg+xml",
        "size": 0,
        "sha256": "",
        "content": "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
        "community_ids": [community_id],
    });
    let (status, file) = send(&router, Method::POST, "/api/files", Some(new)).await;
    assert_eq!(status, StatusCode::CREATED, "no upload first");
    assert_eq!(file["size"], json!(41));
    let id = file["id"].as_str().expect("an id");

    for path in [
        format!("/api/files/{id}/content"),
        format!("/api/sync/bytes/app_files/{id}/content"),
    ] {
        let (status, headers, body) = send_with(
            &router.router,
            Some(&router.token),
            None,
            Method::GET,
            &path,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert_eq!(headers[header::CONTENT_TYPE], "image/svg+xml");
        assert_eq!(headers[header::CONTENT_SECURITY_POLICY], "sandbox");
        assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
        assert_eq!(body, json!("<svg xmlns=\"http://www.w3.org/2000/svg\"/>"));
    }
    let (_, headers, _) = send_with(
        &router.router,
        Some(&router.token),
        None,
        Method::GET,
        &format!("/api/files/{id}/content?download=1"),
        None,
    )
    .await;
    assert_eq!(
        headers[header::CONTENT_DISPOSITION],
        "attachment; filename*=UTF-8''smile"
    );
}

#[tokio::test]
async fn sync_push_applies_an_event_and_pull_returns_the_row() {
    let (router, post) = test_router_with_a_post().await;
    let event = json!({
        "id": "01900000-0000-7000-8000-000000000001",
        "table": "app_posts",
        "row_id": post["post"]["id"],
        "type": "update",
        "base_version": 1,
        "base": { "body": "the first post" },
        "changes": { "body": "pushed" },
        "made_at": "2026-11-08T10:00:00Z"
    });
    let (status, body) = send(
        &router,
        Method::POST,
        "/api/sync/push",
        Some(json!({ "events": [event] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["events"][0]["status"], json!("applied"));
    assert_eq!(body["events"][0]["version"], json!(2));
    assert_eq!(body["events"][0]["server"]["row"]["body"], json!("pushed"));

    let (status, body) = send(&router, Method::POST, "/api/sync/pull", Some(json!({}))).await;
    assert_eq!(status, StatusCode::OK);
    let tables: Vec<&str> = body["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["table"].as_str().unwrap())
        .collect();
    assert_eq!(
        tables,
        [
            "app_users",
            "app_communities",
            "app_users_communities",
            "app_posts",
            "app_posts_communities"
        ],
        "her row, her sign-up's community, the post and where it is"
    );
    assert_eq!(body["rows"][3]["row"]["body"], json!("pushed"));
    assert_eq!(body["next"], Value::Null);
    assert_eq!(body["resync"], json!(false));
    assert!(body["cursor"]["global_sync_version"].is_string());
}

#[tokio::test]
async fn sync_push_takes_a_request_up_to_the_most_a_device_sends_and_no_larger() {
    let router = test_router().await;
    let event = |body: String| {
        json!({
            "id": uuid::Uuid::now_v7(),
            "table": "app_posts",
            "row_id": uuid::Uuid::now_v7(),
            "type": "create",
            "base_version": 0,
            "base": {},
            "changes": { "body": body },
            "made_at": "2026-11-08T10:00:00Z"
        })
    };
    let longest = "a".repeat(app_core::data::app_posts::MAX_BODY_LENGTH);
    let four_megabytes: Vec<Value> = (0..400).map(|_| event(longest.clone())).collect();
    let (status, body) = send(
        &router,
        Method::POST,
        "/api/sync/push",
        Some(json!({ "events": four_megabytes })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "over the 2 MB of the other routes");
    assert_eq!(body["events"].as_array().expect("answers").len(), 400);

    let over = "a".repeat(app_core::sync::MAX_PUSH_BYTES);
    let (status, _) = send(
        &router,
        Method::POST,
        "/api/sync/push",
        Some(json!({ "events": [event(over.clone())] })),
    )
    .await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    let (status, _) = send(
        &router,
        Method::POST,
        "/api/posts",
        Some(json!({ "body": over, "community_ids": [] })),
    )
    .await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE, "2 MB elsewhere");
}

#[tokio::test]
async fn sync_push_rejects_a_malformed_request() {
    let router = test_router().await;
    let (status, _) = send(
        &router,
        Method::POST,
        "/api/sync/push",
        Some(json!({ "events": [{ "id": "x" }] })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn current_user_get_shows_their_email_permissions_and_entitlements() {
    let router = test_router().await;
    let (status, me) = get(&router, "/api/users/current").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["name"], json!("alice"));
    assert_eq!(me["email"], json!("alice@example.com"));
    assert_eq!(me["permissions"], json!([]), "no user roles");
    assert_eq!(
        me["entitlements"],
        json!({ "features": [], "limits": {} }),
        "the template's grants give nothing"
    );
}

#[tokio::test]
async fn current_user_update_changes_their_name() {
    let router = test_router().await;
    let (status, me) = send(
        &router,
        Method::PUT,
        "/api/users/current",
        Some(json!({ "name": " Alice B " })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["name"], json!("Alice B"));
    assert_eq!(me["email"], json!("alice@example.com"));
    let (_, me) = get(&router, "/api/users/current").await;
    assert_eq!(me["name"], json!("Alice B"));

    let (status, _) = send(
        &router,
        Method::PUT,
        "/api/users/current",
        Some(json!({ "name": " " })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn files_uploads_are_refused_to_a_trial_user() {
    let router = test_router().await;
    let (status, headers, _) = send_with(
        &router.router,
        None,
        None,
        Method::POST,
        "/api/accounts/trial",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let cookie = headers[header::SET_COOKIE]
        .to_str()
        .expect("a cookie")
        .split(';')
        .next()
        .expect("its value")
        .to_string();

    let (status, _, _) = send_with(
        &router.router,
        None,
        Some(&cookie),
        Method::POST,
        "/api/files/uploads",
        Some(json!({ "content_type": "text/plain", "size": 5, "sha256": "0".repeat(64) })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "no files on a trial"
    );
}

#[tokio::test]
async fn invites_create_mails_a_link_whose_code_joins_a_private_community() {
    let router = test_router().await;
    let (status, community) = send(
        &router,
        Method::POST,
        "/api/communities",
        Some(json!({ "name": "Hidden", "visibility": "private", "join_policy": "invite" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let community_id = community["id"].as_str().unwrap();
    let bob = signed_up(&router.deployment, &router.mailer, "bob@example.com").await;
    let (status, invite) = send(
        &router,
        Method::POST,
        &format!("/api/communities/{community_id}/invites"),
        Some(json!({ "email": "bob@example.com" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{invite}");
    assert!(
        invite.get("code_hash").is_none(),
        "the hash stays on the server"
    );

    let mail = router
        .mailer
        .last_sent_to("bob@example.com")
        .expect("mailed");
    let start = mail.text.find("/invites/").expect("a link") + "/invites/".len();
    let code: String = mail.text[start..]
        .chars()
        .take_while(char::is_ascii_hexdigit)
        .collect();
    let (status, listed) = send_as(
        &router.router,
        Some(&bob.token),
        Method::GET,
        "/api/invites",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(listed[0]["community"]["name"], json!("Hidden"));
    let (status, shown) = send_as(
        &router.router,
        Some(&bob.token),
        Method::GET,
        &format!("/api/invites/codes/{code}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(shown["created_by"]["name"], json!("alice"));
    let (status, membership) = send_as(
        &router.router,
        Some(&bob.token),
        Method::POST,
        &format!("/api/invites/codes/{code}/accept"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{membership}");
    assert_eq!(membership["community_id"], json!(community_id));
    let (_, listed) = send_as(
        &router.router,
        Some(&bob.token),
        Method::GET,
        "/api/invites",
        None,
    )
    .await;
    assert_eq!(listed, json!([]));
}

#[tokio::test]
async fn invites_create_past_a_limit_is_429() {
    let router = test_router().await;
    let (_, community) = send(
        &router,
        Method::POST,
        "/api/communities",
        Some(json!({ "name": "Hidden", "visibility": "private", "join_policy": "invite" })),
    )
    .await;
    let path = format!(
        "/api/communities/{}/invites",
        community["id"].as_str().unwrap()
    );
    let body = json!({ "email": "bob@example.com" });
    for _ in 0..app_core::limits::action("invites_per_email").max {
        let (status, _) = send(&router, Method::POST, &path, Some(body.clone())).await;
        assert_eq!(status, StatusCode::CREATED);
    }
    let (status, refused) = send(&router, Method::POST, &path, Some(body)).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{refused}");
    assert!(
        refused["error"]
            .as_str()
            .unwrap()
            .contains("Try again later")
    );
}

#[tokio::test]
async fn join_requests_create_and_approve_make_a_member() {
    let router = test_router().await;
    let (status, community) = send(
        &router,
        Method::POST,
        "/api/communities",
        Some(json!({ "name": "Asking", "join_policy": "request" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let community_id = community["id"].as_str().unwrap();
    let bob = signed_up(&router.deployment, &router.mailer, "bob@example.com").await;
    let (status, refused) = send_as(
        &router.router,
        Some(&bob.token),
        Method::POST,
        &format!("/api/communities/{community_id}/membership"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{refused}");

    let (status, request) = send_as(
        &router.router,
        Some(&bob.token),
        Method::POST,
        &format!("/api/communities/{community_id}/join-requests"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{request}");
    let (status, waiting) = get(
        &router,
        &format!("/api/communities/{community_id}/join-requests"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(waiting[0]["user"]["name"], json!("bob"));

    let request_id = request["id"].as_str().unwrap();
    let (status, membership) = send(
        &router,
        Method::POST,
        &format!("/api/join-requests/{request_id}/approve"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{membership}");
    assert_eq!(membership["community_id"], json!(community_id));
    let (_, mine) = send_as(
        &router.router,
        Some(&bob.token),
        Method::GET,
        "/api/join-requests",
        None,
    )
    .await;
    assert_eq!(mine, json!([]));
}

#[tokio::test]
async fn communities_list_searches_by_name_and_membership_a_page_at_a_time() {
    let router = test_router().await;
    for name in ["Gardening", "Garden Share", "Chess"] {
        let (status, _) = send(
            &router,
            Method::POST,
            "/api/communities",
            Some(json!({ "name": name })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
    }
    let (status, found) = get(&router, "/api/communities?name=GARD&limit=1").await;
    assert_eq!(status, StatusCode::OK, "{found}");
    assert_eq!(found["total"], json!(2));
    assert_eq!(found["rows"][0]["community"]["name"], json!("Garden Share"));
    assert!(found["permitted_ids"]["update"].is_array());

    let (_, mine) = get(&router, "/api/communities?membership=mine&limit=10").await;
    assert_eq!(mine["total"], json!(4), "the three and Personal");
    let (status, _) = get(&router, "/api/communities?limit=501").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn communities_feed_get_pages_by_kind_and_cursor() {
    let router = test_router().await;
    let alice = app_core::app::users::get_by_token(&router.deployment, &router.token)
        .await
        .expect("alice");
    let (_, communities) = get(&router, "/api/communities?limit=500").await;
    let community_id = communities["rows"][0]["community"]["id"].clone();
    let community = community_id.as_str().unwrap().parse().expect("an id");
    let post = app_core::app::posts::create(&router.deployment, &alice, "roses", &[community])
        .await
        .expect("a post");
    app_core::app::comments::create(&router.deployment, &alice, post.id, community, "lovely")
        .await
        .expect("a comment");
    let feed_path = format!("/api/communities/{}/feed", community_id.as_str().unwrap());

    let (status, page) = get(&router, &feed_path).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page["rows"][0]["kind"], json!("comment"));
    assert_eq!(page["rows"][0]["fields"]["body"], json!("lovely"));
    assert_eq!(page["rows"][0]["about"]["label"], json!("roses"));
    assert_eq!(page["rows"][0]["user"]["name"], json!("alice"));
    assert_eq!(page["rows"][1]["kind"], json!("post"));
    assert_eq!(page["next"], json!(null));

    let (status, first) = get(&router, &format!("{feed_path}?limit=1")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(first["rows"].as_array().unwrap().len(), 1);
    let next = &first["next"];
    let (status, second) = get(
        &router,
        &format!(
            "{feed_path}?limit=1&before_at={}&before_id={}",
            next["at"].as_str().unwrap(),
            next["id"].as_str().unwrap()
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(second["rows"][0]["kind"], json!("post"));

    let (_, posts_only) = get(&router, &format!("{feed_path}?kinds=post")).await;
    assert_eq!(posts_only["rows"].as_array().unwrap().len(), 1);
    let (status, _) = get(&router, &format!("{feed_path}?kinds=poem")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, _) = get(&router, &format!("/api/communities/{MISSING_ID}/feed")).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn personal_feed_get_lists_others_comments_on_the_users_posts() {
    let router = test_router().await;
    let deployment = &router.deployment;
    let alice = app_core::app::users::get_by_token(deployment, &router.token)
        .await
        .expect("alice");
    let bob = app_core::app::users::create(deployment, "bob@example.com", "bob")
        .await
        .expect("bob");
    let community = app_core::app::communities::create(
        deployment,
        &alice,
        &app_core::app::communities::CommunityNew::public_open("Garden"),
    )
    .await
    .expect("a community");
    app_core::app::memberships::create(deployment, &bob, community.id)
        .await
        .expect("joined");
    let post = app_core::app::posts::create(deployment, &alice, "roses", &[community.id])
        .await
        .expect("a post");
    app_core::app::comments::create(deployment, &bob, post.id, community.id, "lovely")
        .await
        .expect("bob's comment");

    let (status, page) = get(&router, "/api/users/current/feed").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page["rows"].as_array().unwrap().len(), 1);
    assert_eq!(page["rows"][0]["kind"], json!("comment"));
    assert_eq!(page["rows"][0]["user"]["name"], json!("bob"));
    assert_eq!(page["viewed_until"], json!(null));
    let (status, _) = get(&router, "/api/users/current/feed?limit=0").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn feeds_viewed_update_moves_the_marker_and_the_unseen_count_follows() {
    let router = test_router().await;
    let alice = app_core::app::users::get_by_token(&router.deployment, &router.token)
        .await
        .expect("alice");
    let (_, communities) = get(&router, "/api/communities?limit=500").await;
    let community_id = communities["rows"][0]["community"]["id"].clone();
    let community = community_id.as_str().unwrap().parse().expect("an id");
    for body in ["roses", "tulips"] {
        app_core::app::posts::create(&router.deployment, &alice, body, &[community])
            .await
            .expect("a post");
    }
    let feed_path = format!("/api/communities/{}/feed", community_id.as_str().unwrap());
    let (_, page) = get(&router, &feed_path).await;
    let (status, unseen) = get(&router, &format!("{feed_path}/unseen")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(unseen, json!({ "count": 0 }), "never viewed");

    let older = page["rows"][1]["at"].clone();
    let (status, viewed) = send(
        &router,
        Method::PUT,
        &format!("{feed_path}/viewed"),
        Some(json!({ "viewed_until": older })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(viewed["feed"], json!("community"));
    let (_, unseen) = get(&router, &format!("{feed_path}/unseen")).await;
    assert_eq!(unseen, json!({ "count": 1 }));

    let (status, viewed) = send(
        &router,
        Method::PUT,
        "/api/users/current/feed/viewed",
        Some(json!({ "viewed_until": older })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(viewed["feed"], json!("personal"));
    let (status, unseen) = get(&router, "/api/users/current/feed/unseen").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(unseen, json!({ "count": 0 }), "nobody else did anything");
}

/// The stream of updates opened with the token, its status and its body
/// as it comes.
async fn updates_opened(router: &TestRouter, token: Option<&str>) -> (StatusCode, Body) {
    let mut request = Request::builder().uri("/api/users/current/updates");
    if let Some(token) = token {
        request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let request = request.body(Body::empty()).expect("a request");
    let response = router
        .router
        .clone()
        .oneshot(request)
        .await
        .expect("a response");
    assert!(
        response.status() != StatusCode::OK
            || response.headers()[header::CONTENT_TYPE] == "text/event-stream",
        "server-sent events"
    );
    (response.status(), response.into_body())
}

/// The next piece of the stream; none once it has ended.
async fn updates_next(body: &mut Body) -> Option<String> {
    let frame = tokio::time::timeout(std::time::Duration::from_secs(5), body.frame())
        .await
        .expect("a piece of the stream in time")?
        .expect("a frame");
    let data = frame.into_data().expect("data");
    Some(String::from_utf8_lossy(&data).into_owned())
}

#[tokio::test]
async fn updates_stream_sends_each_update_of_its_user_as_json() {
    let router = test_router().await;
    let alice = app_core::app::users::get_by_token(&router.deployment, &router.token)
        .await
        .expect("alice");
    let (status, mut body) = updates_opened(&router, Some(&router.token)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(router.updates.count_of_user(alice.id), 1, "open");

    router.updates.send(alice.id, Update::Sync);
    assert_eq!(
        updates_next(&mut body).await.as_deref(),
        Some("data: {\"kind\":\"sync\"}\n\n")
    );
    router.updates.send(
        alice.id,
        Update::Notification {
            feed: Feed::Personal,
        },
    );
    assert_eq!(
        updates_next(&mut body).await.as_deref(),
        Some("data: {\"kind\":\"notification\",\"feed\":\"personal\"}\n\n")
    );

    drop(body);
    assert_eq!(router.updates.count_of_user(alice.id), 0, "closed with it");
}

#[tokio::test]
async fn updates_stream_needs_a_signed_in_user() {
    let router = test_router().await;
    let (status, _) = updates_opened(&router, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = updates_opened(&router, Some("not-a-token")).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn updates_stream_ends_when_its_user_signs_out() {
    let router = test_router().await;
    let (_, mut body) = updates_opened(&router, Some(&router.token)).await;

    let (status, _) = send(&router, Method::DELETE, "/api/accounts/sign-out", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(updates_next(&mut body).await, None, "ended");
}

/// Runs git in the directory, for a test's repository.
fn git_in(directory: &std::path::Path, args: &[&str]) {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(directory)
        .args(args)
        .output()
        .expect("git runs");
    assert!(output.status.success(), "git {args:?} failed");
}

#[tokio::test]
async fn projects_create_with_the_bearer_token_alone_then_list_and_get() {
    let router = test_router().await;
    let folder = std::env::temp_dir().join(format!("arc-projects-{}", uuid::Uuid::now_v7()));
    let repository = folder.join("arc");
    std::fs::create_dir_all(&repository).expect("made");
    git_in(&repository, &["init", "-q", "-b", "main"]);
    git_in(
        &repository,
        &[
            "-c",
            "user.email=test@example.com",
            "-c",
            "user.name=Test",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "Initial commit",
        ],
    );
    let alice = app_core::app::users::get_by_token(&router.deployment, &router.token)
        .await
        .expect("alice");
    let (_, communities) = get(&router, "/api/communities?limit=500").await;
    let community_id = communities["rows"][0]["community"]["id"].clone();
    let community = community_id.as_str().unwrap().parse().expect("an id");
    app_core::app::communities::update_settings(
        &router.deployment,
        &alice,
        community,
        &json!({ "projects_repository_directories": [folder.display().to_string()] }),
    )
    .await
    .expect("the settings");
    let new = json!({
        "community_id": community_id,
        "name": "Sign-in providers",
        "repository_path": repository.display().to_string(),
        "base_branch": "main",
    });

    let cookie = format!("token={}", router.token);
    let (status, _, _) = send_with(
        &router.router,
        None,
        Some(&cookie),
        Method::POST,
        "/api/projects",
        Some(new.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "the cookie is not read");
    assert!(!repository.join(".worktrees").exists());

    let (status, created) = send(&router, Method::POST, "/api/projects", Some(new)).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(created["branch"], json!("sign-in-providers"));
    assert_eq!(created["status"], json!("active"));
    assert!(repository.join(".worktrees/sign-in-providers").exists());

    let (status, listed) = get(&router, &format!("/api/projects?community_id={community}")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(listed, json!([created]));
    let path = format!("/api/projects/{}", created["id"].as_str().unwrap());
    let (status, shown) = get(&router, &path).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(shown, created);
    let (status, _) = get(&router, &format!("/api/projects/{MISSING_ID}")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, changes) = get(&router, &format!("{path}/code_changes")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(changes["files"], json!([]), "a new branch changed nothing");
    assert_eq!(changes["git"]["branch"], json!("sign-in-providers"));
    let (status, git_status) = get(&router, &format!("{path}/git_status")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(git_status["worktree_missing"], json!(false));
    assert_eq!(git_status["git"]["branch"], json!("sign-in-providers"));
    assert_eq!(git_status["git"]["dirty"], json!(false));
    let missing = format!("/api/projects/{MISSING_ID}/git_status");
    let (status, _) = get(&router, &missing).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let missing = format!("/api/projects/{MISSING_ID}/code_changes");
    let (status, _) = get(&router, &missing).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let worktree = repository.join(".worktrees/sign-in-providers");
    std::fs::write(worktree.join("new.txt"), "new").expect("written");
    let (status, whole) = get(&router, &format!("{path}/code_changes/file?path=new.txt")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(whole["path"], json!("new.txt"));
    assert_eq!(whole["lines"].as_array().map(Vec::len), Some(1));
    let (status, _) = get(
        &router,
        &format!("{path}/code_changes/file?path=missing.txt"),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let reviews_comments = format!("{path}/reviews_comments");
    let new_comment = json!({ "path": "new.txt", "line": 1, "body": "Why new?" });
    let (status, comment) = send(&router, Method::POST, &reviews_comments, Some(new_comment)).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(comment["line_text"], json!("new"));
    let missing_line = json!({ "path": "new.txt", "line": 5, "body": "Hm" });
    let (status, _) = send(&router, Method::POST, &reviews_comments, Some(missing_line)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let comment_path = format!("/api/reviews_comments/{}", comment["id"].as_str().unwrap());
    let edit = json!({ "body": "Why a new file?" });
    let (status, updated) = send(&router, Method::PUT, &comment_path, Some(edit)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["body"], json!("Why a new file?"));
    let resolved = json!({ "resolved": true });
    let (status, _) = send(
        &router,
        Method::PUT,
        &format!("{comment_path}/resolved"),
        Some(resolved),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::CONFLICT,
        "a draft's comment isn't resolved"
    );
    let (status, reviews) = get(&router, &format!("{path}/reviews")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(reviews[0]["review"]["number"], json!(1));
    assert_eq!(reviews[0]["comments"], json!([updated]));
    let review_path = format!(
        "/api/reviews/{}",
        reviews[0]["review"]["id"].as_str().unwrap()
    );
    let (status, review) = get(&router, &review_path).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(review, reviews[0]);
    let (status, _, _) = send_with(
        &router.router,
        None,
        Some(&cookie),
        Method::POST,
        &format!("{review_path}/submit"),
        Some(json!({ "note": "" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "the cookie is not read");
    let (status, answers) = get(&router, &format!("{path}/reviews_answers")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(answers, json!([]), "a draft has no answers");
    let (status, _) = get(&router, &format!("{review_path}/answers")).await;
    assert_eq!(status, StatusCode::CONFLICT, "a draft has no agent");
    let (status, _, _) = send_with(
        &router.router,
        None,
        Some(&cookie),
        Method::POST,
        &format!("{review_path}/messages"),
        Some(json!({ "body": "Thanks" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "the cookie is not read");
    let (status, _) = send(
        &router,
        Method::POST,
        &format!("{review_path}/messages"),
        Some(json!({ "body": "Thanks" })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::CONFLICT,
        "a draft has no agent to send to"
    );
    let (status, _) = send(&router, Method::DELETE, &comment_path, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = get(&router, &comment_path).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let message = json!({ "message": "A new file" });
    let commits = format!("{path}/commits");
    let (status, _, _) = send_with(
        &router.router,
        None,
        Some(&cookie),
        Method::POST,
        &commits,
        Some(message.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "the cookie is not read");
    let (status, committed) = send(&router, Method::POST, &commits, Some(message.clone())).await;
    assert_eq!(status, StatusCode::CREATED);
    assert!(committed["commit"].is_string());
    let (status, _) = send(&router, Method::POST, &commits, Some(message)).await;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "nothing to commit"
    );

    let plans =
        std::path::PathBuf::from(created["artifacts_directory"].as_str().unwrap()).join("plans");
    std::fs::create_dir_all(plans.join("plans-in-arc/questions")).expect("folders");
    std::fs::write(
        plans.join("plans-in-arc/plan.md"),
        "# Plans in Arc\n\n## Questions [→](questions/00.md)\n\n- [ ] Where does a → open? [→](questions/05.md)\n",
    )
    .expect("written");
    std::fs::write(
        plans.join("plans-in-arc/questions/05.md"),
        "# Where does a → open?\n\nSee [the list](00.md).",
    )
    .expect("written");
    let (status, listed) = get(&router, &format!("{path}/plans")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(listed["plans"][0]["slug"], json!("plans-in-arc"));
    assert_eq!(listed["plans"][0]["open_count"], json!(1));
    let (status, plan) = get(&router, &format!("{path}/plans/plans-in-arc")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(plan["title"], json!("Plans in Arc"));
    assert_eq!(
        plan["open"][0]["lines"][0]["link"],
        json!("questions/05.md")
    );
    let (status, file) = get(
        &router,
        &format!("{path}/plans/plans-in-arc/files/questions/05.md"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        file["lines"][0]["html"],
        json!("See <a href=\"#plan-file:questions/00.md\">the list</a>.")
    );
    let (status, _) = get(
        &router,
        &format!("{path}/plans/plans-in-arc/files/questions/04.md"),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = get(
        &router,
        &format!("{path}/plans/plans-in-arc/files/..%2F..%2Fplan.md"),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let new_plan = json!({ "name": "Billing", "prompt": "Interview me." });
    let (status, _, _) = send_with(
        &router.router,
        None,
        Some(&cookie),
        Method::POST,
        &format!("{path}/plans"),
        Some(new_plan),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "the cookie is not read");
    let (status, _) = send(
        &router,
        Method::POST,
        &format!("{path}/plans"),
        Some(json!({ "name": " ?! " })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "a name is needed");

    let plan_comment =
        json!({ "plan": "plans-in-arc", "path": "plan.md", "line": 5, "body": "Wide?" });
    let (status, comment) =
        send(&router, Method::POST, &reviews_comments, Some(plan_comment)).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(
        comment["line_text"],
        json!("- [ ] Where does a → open? [→](questions/05.md)")
    );
    let (status, plan_reviews) = get(&router, &format!("{path}/plans/plans-in-arc/reviews")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(plan_reviews[0]["review"]["plan"], json!("plans-in-arc"));
    assert_eq!(plan_reviews[0]["comments"], json!([comment]));
    let (status, answers) = get(
        &router,
        &format!("{path}/plans/plans-in-arc/reviews_answers"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(answers, json!([]), "a draft has no answers");
    let close = format!(
        "/api/reviews/{}/close",
        plan_reviews[0]["review"]["id"].as_str().unwrap()
    );
    let (status, _) = send(&router, Method::POST, &close, None).await;
    assert_eq!(status, StatusCode::CONFLICT, "a draft isn't closed");

    let (status, rebased) = send(&router, Method::POST, &format!("{path}/rebases"), None).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(rebased["outcome"], json!("already_up_to_date"));

    let (status, merged) = send(&router, Method::POST, &format!("{path}/merge"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(merged["status"], json!("merged"));
    assert!(repository.join("new.txt").exists(), "main moved");
    assert!(!worktree.exists());
    let (status, _) = get(&router, &format!("{path}/code_changes")).await;
    assert_eq!(status, StatusCode::CONFLICT, "no worktree to compare");
    let (status, git_status) = get(&router, &format!("{path}/git_status")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(git_status, json!(null), "no worktree to read");
    let (status, _) = send(&router, Method::POST, &format!("{path}/close"), None).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "merged already");
    std::fs::remove_dir_all(&folder).expect("removed");
}

#[tokio::test]
async fn agents_create_with_the_bearer_token_alone_and_list() {
    let router = test_router().await;
    let path = format!("/api/projects/{MISSING_ID}/agents");
    let new = json!({ "name": "", "agent": "claude" });

    let cookie = format!("token={}", router.token);
    let (status, _, _) = send_with(
        &router.router,
        None,
        Some(&cookie),
        Method::POST,
        &path,
        Some(new.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "the cookie is not read");

    let (status, _) = send(&router, Method::POST, &path, Some(new)).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "no such project");
    let (status, listed) = get(&router, &path).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(listed, json!([]));
    let (status, _) = send(
        &router,
        Method::POST,
        &path,
        Some(json!({ "agent": "cursor" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "no such agent");

    let (status, terminals) = get(&router, "/api/agents/terminals").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        terminals.as_array().and_then(|all| all.last()),
        Some(&json!("tmux"))
    );

    let (status, _) = get(&router, &format!("/api/agents/{MISSING_ID}")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = get(&router, &format!("/api/agents/{MISSING_ID}/messages")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let path = format!("/api/agents/{MISSING_ID}");
    let (status, _, _) = send_with(
        &router.router,
        None,
        Some(&cookie),
        Method::DELETE,
        &path,
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "Stop: the cookie is not read"
    );
    let (status, _) = send(&router, Method::DELETE, &path, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "Stop");

    for path in ["prompts", "prompt_files", "terminal_window", "terminal"] {
        let path = format!("/api/agents/{MISSING_ID}/{path}");
        let body = json!({ "prompt": "Fix it", "media_type": "image/png", "data_base64": "" });
        let (status, _, _) = send_with(
            &router.router,
            None,
            Some(&cookie),
            Method::POST,
            &path,
            Some(body.clone()),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "{path}: the cookie is not read"
        );
        let (status, _) = send(&router, Method::POST, &path, Some(body)).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
    }
}

/// Never sends the routes that start the Quick Agent with the bearer
/// token: they would start a real terminal.
#[tokio::test]
async fn quick_agent_routes_take_the_bearer_token_alone_and_save_its_settings() {
    let router = test_router().await;
    let cookie = format!("token={}", router.token);
    for (method, path) in [
        (Method::GET, "/api/quick_agent"),
        (Method::PUT, "/api/quick_agent"),
        (Method::GET, "/api/quick_agent/messages"),
        (Method::POST, "/api/quick_agent/prompts"),
        (Method::POST, "/api/quick_agent/prompt_files"),
        (Method::POST, "/api/quick_agent/terminal"),
    ] {
        let body = (method != Method::GET).then(|| json!({ "prompt": "/clear" }));
        let (status, _, _) =
            send_with(&router.router, None, Some(&cookie), method, path, body).await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "{path}: the cookie is not read"
        );
    }

    let (status, quick_agent) = get(&router, "/api/quick_agent").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(quick_agent["settings"]["command"], json!("claude"));
    assert_eq!(
        quick_agent["settings"]["files_directory"],
        json!("~/.arc/quick-agent")
    );
    assert_eq!(quick_agent["terminal"], Value::Null);

    let custom = json!({ "command": "custom", "custom_command": " ", "working_directory": "~", "files_directory": "~/q" });
    let (status, _) = send(&router, Method::PUT, "/api/quick_agent", Some(custom)).await;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "a blank custom command"
    );
    let codex =
        json!({ "command": "codex", "working_directory": "/tmp", "files_directory": "~/q" });
    let (status, saved) = send(&router, Method::PUT, "/api/quick_agent", Some(codex)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(saved["settings"]["command"], json!("codex"));
    assert_eq!(saved["settings"]["working_directory"], json!("/tmp"));
}

#[tokio::test]
async fn pull_requests_match_a_repository_and_fetch_with_the_bearer_token_alone() {
    let router = test_router().await;
    let folder = std::env::temp_dir().join(format!("arc-pull-requests-{}", uuid::Uuid::now_v7()));
    let repository = folder.join("arc");
    std::fs::create_dir_all(&repository).expect("made");
    git_in(&repository, &["init", "-q", "-b", "main"]);
    let alice = app_core::app::users::get_by_token(&router.deployment, &router.token)
        .await
        .expect("alice");
    let (_, communities) = get(&router, "/api/communities?limit=500").await;
    let community_id = communities["rows"][0]["community"]["id"].clone();
    let community = community_id.as_str().unwrap().parse().expect("an id");
    app_core::app::communities::update_settings(
        &router.deployment,
        &alice,
        community,
        &json!({ "projects_repository_directories": [folder.display().to_string()] }),
    )
    .await
    .expect("the settings");
    let link = "https://github.com/chrislaskey/arc/pull/12";

    let path = format!(
        "/api/pull_requests/repository?community_id={}&url={}",
        community_id.as_str().unwrap(),
        "https%3A%2F%2Fgithub.com%2Fchrislaskey%2Farc%2Fpull%2F12"
    );
    let (status, github_cli) = get(&router, "/api/github_cli").await;
    assert_eq!(status, StatusCode::OK);
    assert!(github_cli["installed"].is_boolean(), "{github_cli}");

    let (status, matched) = get(&router, &path).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(matched["link"]["number"], json!(12));
    assert_eq!(
        matched["repository"]["path"],
        json!(repository.display().to_string())
    );

    let fetch = json!({
        "community_id": community_id,
        "url": link,
        "repository_path": repository.display().to_string(),
    });
    let projects = json!({
        "community_id": community_id,
        "repository_path": repository.display().to_string(),
        "pull_requests": [],
    });
    let cookie = format!("token={}", router.token);
    for (path, body) in [
        ("/api/pull_requests/fetch", fetch.clone()),
        ("/api/pull_requests/stack/fetch", fetch.clone()),
        ("/api/pull_requests/projects", projects),
    ] {
        let (status, _, _) = send_with(
            &router.router,
            None,
            Some(&cookie),
            Method::POST,
            path,
            Some(body),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "{path}: the cookie is not read"
        );
    }
    let (status, refused) = send(
        &router,
        Method::POST,
        "/api/pull_requests/fetch",
        Some(fetch),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "no remote on GitHub"
    );
    assert!(
        refused.to_string().contains("github.com/chrislaskey/arc"),
        "{refused}"
    );
    std::fs::remove_dir_all(&folder).ok();
}

#[tokio::test]
async fn artifacts_links_file_with_an_unknown_token_is_404_and_sandboxed() {
    let router = test_router().await;
    let (status, headers, _) = send_with(
        &router.router,
        None,
        None,
        Method::GET,
        "/api/artifacts_links/not-a-token/plan.md",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let policy = headers
        .get(header::CONTENT_SECURITY_POLICY)
        .and_then(|policy| policy.to_str().ok());
    assert!(
        policy.is_some_and(|policy| policy.starts_with("sandbox ")),
        "{policy:?}"
    );
    let project = uuid::Uuid::now_v7();
    let (status, _) = send_as(
        &router.router,
        None,
        Method::POST,
        &format!("/api/projects/{project}/artifacts_links"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "a link takes the token");
}

//! Calls each operation of the document over HTTP and over MCP.

use std::error::Error;
use std::future::ready;
use std::sync::{Arc, Mutex, PoisonError};

use axum::{
    http::{Extensions, StatusCode},
    response::{IntoResponse as _, Response},
};
use example_by_hand::api::{
    Host, MARKED, OPERATIONS, Operation, Proceed, Refusal, Requirement, Service, from_request,
    service::{
        AddNotesRequest, AddNotesResponse, ChangeNotesRequest, ChangeNotesServerResponse,
        CountNotesBy, CountNotesResponse, CountNotesServerResponse,
        CountNotesServerResponseOkHeaders, DeleteAllReadersResponse, DeleteReaderResponse,
        DeleteReaderResponseNotFoundHeaders, ForgetReadersResponse, GetNoteResponse,
        GetNoteResponseOkHeaders, ListReadersQuery, ListReadersServerResponse,
        ListReadersServerResponseOkHeaders, Note, NotesApi, Problem, PutReaderResponse,
        ReadLetterResponse, Reader, ReaderKind, ReadersApi,
    },
};
use rmcp::{
    RoleClient, ServiceExt,
    model::{CallToolRequestParams, CallToolResult, Tool},
    service::RunningService,
};
use serde_json::{Value, json};
use tokio::net::TcpListener;

mod host;

type Failed = Box<dyn Error + Send + Sync>;
type Checked = Result<(), Failed>;

/// Writes down what comes to the logic, as a log would show it.
#[derive(Clone, Default)]
struct Room(Arc<Mutex<Vec<String>>>);

impl Room {
    fn note(&self, what: String) {
        if let Some(work) = from_request::<host::Work>() {
            work.write(&what);
        }
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(what);
    }

    /// How many calls came with the word.
    fn count(&self, word: &str) -> usize {
        let seen = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        seen.iter().filter(|line| line.contains(word)).count()
    }

    /// The last call that came.
    fn last(&self) -> String {
        let seen = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        seen.last().cloned().unwrap_or_default()
    }
}

fn reader(id: &str) -> Reader {
    let mut reader = Reader::new(id.to_owned(), ReaderKind::GrownUp);
    reader.pin = Some("1234".to_owned());
    reader
}

#[async_trait::async_trait]
impl ReadersApi for Room {
    async fn list_readers(
        &self,
        page_key: Option<String>,
        limit: Option<i32>,
        x_trace_id: Option<String>,
        lang: Option<String>,
    ) -> ListReadersServerResponse {
        self.note(format!("{page_key:?} {limit:?} {x_trace_id:?} {lang:?}"));
        if page_key.as_deref() == Some("old") {
            let message = "The key is too old.".to_owned();
            return ListReadersServerResponse::Default(StatusCode::GONE, Problem { message });
        }
        let headers = ListReadersServerResponseOkHeaders {
            x_next_key: Some("key-2".to_owned()),
            x_total: "2".to_owned(),
        };
        ListReadersServerResponse::Ok(vec![reader("1"), reader("2")], headers)
    }

    async fn put_reader(&self, id: String, body: Reader) -> PutReaderResponse {
        self.note(format!("{id} {body:?}"));
        if id == "new" {
            return PutReaderResponse::NoContent;
        }
        PutReaderResponse::Ok(body)
    }

    async fn delete_reader(&self, id: String) -> DeleteReaderResponse {
        self.note(format!("{id} is out"));
        assert_ne!(id, "panic", "a word that nobody may see");
        if id == "1" {
            return DeleteReaderResponse::NoContent;
        }
        let headers = DeleteReaderResponseNotFoundHeaders {
            retry_after: Some("5".to_owned()),
        };
        let message = "There is no such reader.".to_owned();
        DeleteReaderResponse::NotFound(Problem { message }, headers)
    }

    async fn delete_all_readers(&self) -> DeleteAllReadersResponse {
        self.note("everybody is out".to_owned());
        DeleteAllReadersResponse::NoContent
    }

    async fn forget_readers(&self) -> ForgetReadersResponse {
        self.note("everything is forgotten".to_owned());
        ForgetReadersResponse::NoContent
    }

    async fn read_letter(&self, id: String) -> ReadLetterResponse {
        ReadLetterResponse::Ok(format!("Dear {id}"))
    }
}

#[async_trait::async_trait]
impl NotesApi for Room {
    async fn add_notes(&self, body: Option<AddNotesRequest>) -> AddNotesResponse {
        self.note(serde_json::to_string(&body).unwrap_or_default());
        AddNotesResponse::NoContent
    }

    async fn count_notes(&self, by: Option<CountNotesBy>) -> CountNotesServerResponse {
        self.note(format!("{by:?}"));
        let headers = CountNotesServerResponseOkHeaders {
            x_total: "3".to_owned(),
        };
        let days = [("Friday".to_owned(), 1), ("Sunday".to_owned(), 2)];
        let days = CountNotesResponse {
            additional_properties: days.into(),
        };
        CountNotesServerResponse::Ok(days, headers)
    }

    async fn change_notes(&self, body: Option<ChangeNotesRequest>) -> ChangeNotesServerResponse {
        self.note(format!("{body:?}"));
        self.note(serde_json::to_string(&body).unwrap_or_default());
        ChangeNotesServerResponse::Ok(3)
    }

    async fn get_note(&self, id: i64) -> GetNoteResponse {
        let note = Note {
            answer_to: None,
            colours: None,
            from: None,
            is_loud: None,
            links: None,
            place: None,
            text: format!("Note {id}"),
        };
        let headers = GetNoteResponseOkHeaders {
            e_tag: "\"7\"".to_owned(),
        };
        GetNoteResponse::Ok(note, headers)
    }
}

#[derive(Clone)]
struct Everyone;

impl Host for Everyone {
    fn shows(&self, _: &'static Operation, _: &Extensions) -> impl Future<Output = bool> + Send {
        ready(true)
    }

    async fn call(
        &self,
        _: &'static Operation,
        request: Extensions,
        proceed: Proceed<'_>,
    ) -> Response {
        proceed.run(request).await
    }

    fn refuse(&self, _: &'static Operation, refusal: Refusal) -> Response {
        refusal.into_response()
    }
}

async fn http(room: &Room) -> Result<String, Failed> {
    http_with(room, Everyone).await
}

async fn http_with(room: &Room, host: impl Host) -> Result<String, Failed> {
    let routes = Service::new(room.clone(), host).routes();
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = format!("http://{}", listener.local_addr()?);
    tokio::spawn(async move { axum::serve(listener, routes).await });
    Ok(address)
}

/// A client that talks to the tools over a pipe, without HTTP.
async fn mcp(room: &Room) -> Result<RunningService<RoleClient, ()>, Failed> {
    mcp_with(room, Everyone).await
}

async fn mcp_with(room: &Room, host: impl Host) -> Result<RunningService<RoleClient, ()>, Failed> {
    let (ours, theirs) = tokio::io::duplex(4096);
    let tools = Service::new(room.clone(), host).tools();
    tokio::spawn(async move {
        let server = tools.serve(theirs).await?;
        server.waiting().await?;
        Ok::<(), Failed>(())
    });
    Ok(().serve(ours).await?)
}

/// Calls a tool, and holds the result against what the tool says of it, as a client does.
async fn call(room: &Room, name: &str, arguments: Value) -> Result<CallToolResult, Failed> {
    let client = mcp(room).await?;
    let tools: Vec<Tool> = client.list_all_tools().await?;
    let tool = tools.into_iter().find(|tool| tool.name == name);
    let tool = tool.ok_or("no such tool")?;
    let arguments = arguments.as_object().cloned().unwrap_or_default();
    let call = CallToolRequestParams::new(name.to_owned()).with_arguments(arguments);
    let result = client.call_tool(call).await?;
    if result.is_error == Some(false)
        && let Some(schema) = tool.output_schema
    {
        let schema = Value::Object((*schema).clone());
        let answer = result
            .structured_content
            .clone()
            .ok_or("no structured answer")?;
        jsonschema::validate(&schema, &answer).map_err(|error| error.to_string())?;
    }
    Ok(result)
}

fn text(result: &CallToolResult) -> &str {
    let content = result.content.first().and_then(|content| content.as_text());
    content.map_or("", |content| &content.text)
}

const DEFAULTS: &str = concat!(
    r#"{"about":{"age":40,"kind":"person","secret-name":"Zed"},"days":30,"#,
    r#""places":{"attic":{"floor":1,"street-name":"Main Street"},"#,
    r#""cellar":{"floor":null,"street-name":"Main Street"}},"#,
    r#""tree":{"leaves":5,"left":{"leaves":5,"left":{"leaves":2}}},"way":{"floor":2,"#,
    r#""street-name":"Main Street"}}"#
);

#[tokio::test]
async fn defaults_reach_every_depth() -> Checked {
    let room = Room::default();
    let body = json!({
        "about": { "kind": "person", "secret-name": "Zed" },
        "places": { "attic": {}, "cellar": { "floor": null } },
        "tree": { "left": { "left": { "leaves": 2 } } },
        "way": { "floor": 2 },
    });
    let result = call(&room, "change_notes", body.clone()).await?;
    // An older client, as this one, takes only objects as a structure.
    assert_eq!(
        (text(&result), result.structured_content.as_ref()),
        ("3", None)
    );
    let expected: Value = serde_json::from_str(DEFAULTS)?;
    assert_eq!(serde_json::from_str::<Value>(&room.last())?, expected);

    let address = http(&room).await?;
    room.note(String::new());
    let client = reqwest::Client::new();
    let answer = client
        .patch(format!("{address}/notes"))
        .json(&body)
        .send()
        .await?;
    assert_eq!(answer.text().await?, "3");
    assert_eq!(serde_json::from_str::<Value>(&room.last())?, expected);
    Ok(())
}

#[tokio::test]
async fn a_list_can_be_the_body_and_a_body_can_be_left_out() -> Checked {
    let room = Room::default();
    let expected = json!([{
        "colours": ["black", "white"],
        "from": { "row": 1, "shelf": "A" },
        "is-loud": false,
        "links": [],
        "place": { "line": -1, "page": 1 },
        "text": "Quiet!",
    }]);
    let body = json!([{ "from": { "shelf": "A" }, "text": "Quiet!" }]);
    let result = call(&room, "add_notes", json!({ "body": body })).await?;
    assert_eq!(text(&result), "204 No Content");
    assert_eq!(result.structured_content, None);
    assert_eq!(serde_json::from_str::<Value>(&room.last())?, expected);

    call(&room, "add_notes", json!({})).await?;
    assert_eq!(room.last(), "null");
    call(&room, "change_notes", json!({})).await?;
    assert_eq!(room.last(), "null");
    let refused = call(&room, "add_notes", json!({ "body": [] })).await?;
    assert!(text(&refused).contains("min_items"), "{}", text(&refused));
    Ok(())
}

/// The check knows some formats only when it is built with them.
#[tokio::test]
async fn a_format_is_looked_at_over_both() -> Checked {
    let room = Room::default();
    let address = http(&room).await?;
    for (mail, status) in [("jürgen@bücher.example", 204), ("nonsense", 422)] {
        let body = json!([{ "answer-to": mail, "text": "" }]);
        let answer = reqwest::Client::new()
            .post(format!("{address}/notes"))
            .json(&body)
            .send()
            .await?;
        assert_eq!(answer.status(), status);
        let result = call(&room, "add_notes", json!({ "body": body })).await?;
        assert!(
            text(&result).starts_with(&status.to_string()),
            "{}",
            text(&result)
        );
    }
    Ok(())
}

/// The schema lets both numbers pass, and the logic has 32 bits for them.
#[tokio::test]
async fn a_number_that_does_not_fit_is_told_of() -> Checked {
    let room = Room::default();
    let many = json!(99_999_999_999_i64);
    let what = "a value does not fit its format, such as a number that is too large";
    let calls = [
        ("change_notes", json!({ "days": many }), ""),
        (
            "add_notes",
            json!({ "body": [{ "text": "", "place": { "page": many } }] }),
            "/body",
        ),
    ];
    for (tool, arguments, location) in calls {
        let refused = call(&room, tool, arguments).await?;
        let error = json!([{ "code": "format", "location": location, "message": what }]);
        let expected = format!("\"errors\":{error}");
        assert!(text(&refused).contains(&expected), "{}", text(&refused));
        assert_eq!(room.last(), "");
    }
    Ok(())
}

#[tokio::test]
async fn a_name_can_stand_in_the_address_and_in_the_body() -> Checked {
    let room = Room::default();
    let body = json!({ "id": "2", "kind": "grown-up" });
    let result = call(&room, "put_reader", json!({ "id": "1", "body": body })).await?;
    assert_eq!(result.structured_content.as_ref(), Some(&body));
    assert!(room.last().starts_with("1 Reader {"), "{}", room.last());
    let result = call(&room, "put_reader", json!({ "id": "new", "body": body })).await?;
    assert_eq!(text(&result), "204 No Content");
    Ok(())
}

#[tokio::test]
async fn headers_are_a_part_of_a_result() -> Checked {
    let room = Room::default();
    let result = call(&room, "list_readers", json!({ "limit": 2 })).await?;
    let one = |id: &str| json!({ "id": id, "kind": "grown-up", "pin": "1234" });
    let expected = json!({ "body": [one("1"), one("2")], "X-Total": 2, "X-Next-Key": "key-2" });
    assert_eq!(result.structured_content, Some(expected));
    let result = call(&room, "get_note", json!({ "id": 7 })).await?;
    let expected = json!({ "text": "Note 7", "ETag": "\"7\"" });
    assert_eq!(result.structured_content, Some(expected));

    // A day could have the name of the header.
    let result = call(&room, "count_notes", json!({})).await?;
    let expected = json!({ "body": { "Friday": 1, "Sunday": 2 }, "X-Total": 3 });
    assert_eq!(result.structured_content, Some(expected));
    assert_eq!(room.last(), "Some(Day)");
    call(&room, "count_notes", json!({ "by": "week" })).await?;
    assert_eq!(room.last(), "Some(Week)");

    let result = call(&room, "delete_reader", json!({ "id": "9" })).await?;
    let expected = "404 Not Found\nretry-after: 5\n{\"message\":\"There is no such reader.\"}";
    assert_eq!((result.is_error, text(&result)), (Some(true), expected));
    let result = call(&room, "list_readers", json!({ "page-key": "old" })).await?;
    let expected = "410 Gone\n{\"message\":\"The key is too old.\"}";
    assert_eq!((result.is_error, text(&result)), (Some(true), expected));
    Ok(())
}

#[tokio::test]
async fn a_parameter_comes_from_everywhere_in_a_request() -> Checked {
    let room = Room::default();
    let expected = r#"Some("key-1") Some(7) Some("me") Some("de")"#;
    let arguments = json!({ "page-key": "key-1", "limit": 7, "X-Trace-Id": "me", "lang": "de" });
    call(&room, "list_readers", arguments).await?;
    assert_eq!(room.last(), expected);

    room.note(String::new());
    let address = http(&room).await?;
    let client = reqwest::Client::new();
    let request = client.get(format!("{address}/readers?page-key=key-1&limit=7"));
    let request = request
        .header("X-Trace-Id", "me")
        .header("Cookie", "lang=de");
    assert_eq!(request.send().await?.status(), 200);
    assert_eq!(room.last(), expected);

    client.get(format!("{address}/readers")).send().await?;
    assert_eq!(room.last(), r#"None Some(10) None Some("en")"#);
    let refused = client
        .get(format!("{address}/readers?limit=51"))
        .send()
        .await?;
    assert_eq!(refused.status(), 422);
    Ok(())
}

#[tokio::test]
async fn what_is_no_json_is_only_over_http() -> Checked {
    let room = Room::default();
    let address = http(&room).await?;
    let letter = reqwest::get(format!("{address}/readers/Ann/letter")).await?;
    assert_eq!(letter.text().await?, "Dear Ann");
    assert!(
        call(&room, "read_letter", json!({ "id": "Ann" }))
            .await
            .is_err()
    );
    Ok(())
}

/// The address of one operation can be an address of another too, and the request must not
/// come to the one that is hidden.
#[tokio::test]
async fn nothing_leads_to_an_operation_that_is_only_inside() -> Checked {
    let room = Room::default();
    let address = http(&room).await?;
    let client = reqwest::Client::new();

    let answer = client.delete(format!("{address}/readers/all")).send();
    assert_eq!(answer.await?.status(), 404);
    assert_eq!(room.last(), "all is out");
    let answer = client.head(format!("{address}/readers")).send().await?;
    assert_eq!(answer.status(), 200);
    assert_eq!(room.last(), r#"None Some(10) None Some("en")"#);

    // Nor does it take the address from the others.
    let body = json!({ "id": "2", "kind": "child" });
    let answer = client.put(format!("{address}/readers/all")).json(&body);
    assert_eq!(answer.send().await?.status(), 200);

    for tool in ["delete_all_readers", "forget_readers"] {
        assert!(call(&room, tool, json!({})).await.is_err(), "{tool}");
    }
    Ok(())
}

#[tokio::test]
async fn no_secret_is_printed_wherever_it_stands() -> Checked {
    let room = Room::default();
    let body = json!({
        "id": "2",
        "kind": "child",
        "pin": "Zed-1",
        "old-pins": ["Zed-2"],
        "home": { "door-code": "Zed-3" },
        "key": { "teeth": "Zed-4" },
        "answers": { "pet": "Zed-5" },
    });
    call(&room, "put_reader", json!({ "id": "1", "body": body })).await?;
    let expected = concat!(
        "1 Reader { address: None, ",
        "answers: Some(ReaderAnswers { additional_properties: *** }), born: None, ",
        "home: Some(Home { door_code: ***, floor: Some(Some(1)), rooms: Some(2.5), ",
        "street_name: Some(\"Main Street\") }), id: \"2\", key: ***, kind: Child, ",
        "old_pins: ***, pin: ***, type: None }"
    );
    assert_eq!(room.last(), expected);

    let about = json!({ "kind": "person", "secret-name": "Zed-6" });
    call(
        &room,
        "change_notes",
        json!({ "about": about, "way": "Zed-7" }),
    )
    .await?;
    let seen = room.0.lock().unwrap_or_else(PoisonError::into_inner);
    let shown = seen
        .iter()
        .rfind(|line| line.starts_with("Some("))
        .ok_or("nothing")?;
    assert!(!shown.contains("Zed"), "{shown}");
    assert!(shown.contains("way: Some(***)"), "{shown}");
    drop(seen);

    let query = ListReadersQuery {
        page_key: Some("Zed-8".to_owned()),
        limit: Some(1),
    };
    assert_eq!(
        format!("{query:?}"),
        "ListReadersQuery { page_key: ***, limit: Some(1) }"
    );
    let headers = ListReadersServerResponseOkHeaders {
        x_next_key: Some("Zed-9".to_owned()),
        x_total: "1".to_owned(),
    };
    let expected = "ListReadersServerResponseOkHeaders { x_next_key: ***, x_total: \"1\" }";
    assert_eq!(format!("{headers:?}"), expected);
    Ok(())
}

#[test]
fn the_program_gets_the_marks_and_who_may_call() -> Checked {
    let operation = |id: &str| OPERATIONS.iter().find(|operation| operation.id == id);
    let put = operation("putReader").ok_or("no putReader")?;
    let need = |scheme, scopes| Requirement { scheme, scopes };
    let both: &[_] = &[need("card", &[]), need("desk", &["readers:write"])];
    assert_eq!(put.security, [both, &[need("key", &[])]]);
    assert_eq!(put.marks.weight, Some(5));
    assert_eq!(put.marks.audit, Some(r#"{"keep":"30 days"}"#));
    assert_eq!(put.marks.topics, Some(&["people", "keys"][..]));
    assert!(operation("addNotes").is_some_and(|add| add.security.is_empty()));
    assert!(operation("delete-reader").is_some_and(|delete| delete.marks.hidden == Some(true)));

    let [marked] = MARKED else {
        return Err("other marks".into());
    };
    assert_eq!(
        (marked.place, marked.marks.owner),
        ("/components/schemas/Reader", Some("desk"))
    );
    Ok(())
}

#[tokio::test]
async fn a_client_reads_what_the_document_says() -> Checked {
    let client = mcp(&Room::default()).await?;
    let info = client.peer_info().ok_or("no info")?;
    assert_eq!(
        info.instructions.as_deref(),
        Some("Keeps the readers of a library and their notes.")
    );
    let tools = client.list_all_tools().await?;
    let tool = |name: &str| {
        tools
            .iter()
            .find(|tool| tool.name == name)
            .ok_or("no such tool")
    };
    let list = tool("list_readers")?;
    assert_eq!(list.title.as_deref(), Some("List the readers"));
    let words = "Gives the readers, one page at a time.";
    assert_eq!(list.description.as_deref(), Some(words));
    let hints = |name: &str| {
        let hints = tool(name)?.annotations.clone().ok_or("no hints")?;
        let writes = (hints.read_only_hint, hints.idempotent_hint);
        Ok::<_, &str>((writes, hints.destructive_hint, hints.open_world_hint))
    };
    let (yes, no) = (Some(true), Some(false));
    assert_eq!(hints("list_readers")?, ((yes, None), None, no));
    assert_eq!(hints("add_notes")?, ((no, no), no, no));
    assert_eq!(hints("change_notes")?, ((no, yes), no, yes));
    assert_eq!(hints("put_reader")?, ((no, yes), yes, no));
    // Nobody marked it, and the method says it.
    assert_eq!(hints("delete_reader")?, ((no, yes), yes, no));
    let words = "Take a reader out\n\nDeprecated.";
    assert_eq!(tool("delete_reader")?.description.as_deref(), Some(words));
    Ok(())
}

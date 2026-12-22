use legado_core::client::LegadoClient;
use legado_core::model::book_source::BookSource;
use std::io::{Read, Write};
use std::net::TcpListener;

fn start_mock() {
    std::thread::spawn(|| {
        let listener = TcpListener::bind("127.0.0.1:18080").expect("bind mock");
        for stream in listener.incoming() {
            let mut stream = match stream { Ok(s) => s, Err(_) => continue };
            let mut buf = [0u8; 4096];
            let n = stream.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            let path = req.lines().next().unwrap_or("").split_whitespace().nth(1).unwrap_or("/").to_string();
            let body = if path.starts_with("/search") {
                r#"{"items":[{"name":"测试书名","author":"作者甲","url":"/book/1","intro":"搜索简介","cover":"/cover.jpg"}]}"#.to_string()
            } else if path == "/book/1" {
                r#"{"name":"测试书名","author":"作者甲","intro":"详情简介","tocUrl":"/toc/1"}"#.to_string()
            } else if path.starts_with("/toc/1") {
                if path.contains("page=2") {
                    r#"{"chapters":[{"title":"第三章 结束","url":"/chap/3"}]}"#.to_string()
                } else {
                    r#"{"chapters":[{"title":"第一章 开始","url":"/chap/1"},{"title":"第二章 继续","url":"/chap/2"}],"next":"/toc/1?page=2"}"#.to_string()
                }
            } else if path == "/chap/1" {
                r#"{"content":"这是第一章的正文内容。\n第二段。"}"#.to_string()
            } else if path == "/chap/2" {
                r#"{"content":"第二章正文。"}"#.to_string()
            } else if path == "/chap/3" {
                r#"{"content":"第三章正文。"}"#.to_string()
            } else {
                "{}".to_string()
            };
            let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body);
            let _ = stream.write_all(resp.as_bytes());
            let _ = stream.flush();
        }
    });
    std::thread::sleep(std::time::Duration::from_millis(150));
}

fn main() {
    start_mock();
    let tmp = std::env::temp_dir().join("legado-probe-data");
    let _ = std::fs::remove_dir_all(&tmp);
    let client = LegadoClient::new(&tmp).expect("init client");
    let src_json = r#"{
      "bookSourceName":"Mock源",
      "bookSourceUrl":"http://127.0.0.1:18080",
      "searchUrl":"/search?q={{key}}&p={{page}}",
      "ruleSearch":{"bookList":"$.items","name":"$.name","author":"$.author","bookUrl":"$.url","intro":"$.intro","coverUrl":"$.cover"},
      "ruleBookInfo":{"name":"$.name","author":"$.author","intro":"$.intro","tocUrl":"$.tocUrl"},
      "ruleToc":{"chapterList":"$.chapters","chapterName":"$.title","chapterUrl":"$.url","nextTocUrl":"$.next"},
      "ruleContent":{"content":"$.content"}
    }"#;
    let source: BookSource = serde_json::from_str(src_json).expect("parse source");
    let books = client.search(&source, "测试", 1).expect("search");
    println!("SEARCH count={} first={:?}", books.len(), books.first().map(|b| (b.name.clone(), b.author.clone(), b.book_url.clone(), b.intro.clone())));
    let book_url = books[0].book_url.clone();
    let info = client.book_info(&source, &book_url).expect("book_info");
    println!("INFO name={} author={} intro={:?} toc={:?}", info.name, info.author, info.intro, info.toc_url);
    let toc = client.chapter_list(&source, info.toc_url.as_deref().unwrap(), &info.book_url).expect("chapter_list");
    println!("TOC count={} items={:?}", toc.len(), toc.iter().map(|c| (c.index, c.title.clone(), c.url.clone())).collect::<Vec<_>>());
    let text = client.content(&source, &toc[0].url, &info.book_url, &info.name, &toc[0].title, toc[0].index).expect("content");
    println!("CONTENT={:?}", text);
}

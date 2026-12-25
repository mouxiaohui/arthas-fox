//! 通过 `./build.ps1 -CheckOnly -LiveTests` 运行。只挂载测试自行启动的子 JVM。

use anyhow::Result;
use arthas_fox::arthas::{Process, Target, connect, jdk, processes};
use arthas_fox::invoke::{Draft, Mode, Output};
use arthas_fox::results::{Response, Tree, extract};
use serde_json::json;
use std::{
    env,
    net::TcpListener,
    process::{Child, Stdio},
    thread::sleep,
    time::Duration,
};
struct Fixture(Child);
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn launch(name: &str) -> Result<(Fixture, Target)> {
    launch_cp(name, &env::var("ARTHAS_FOX_TEST_CP")?)
}
fn start(name: &str, classpath: &str) -> Result<(Fixture, Process)> {
    let child = Fixture(
        jdk("java")
            .arg("-cp")
            .arg(classpath)
            .arg(name)
            .stdout(Stdio::null())
            .spawn()?,
    );
    let pid = child.0.id();
    sleep(Duration::from_millis(1300));
    let process = processes()?
        .into_iter()
        .find(|p| p.pid == pid && p.name == name)
        .unwrap();
    Ok((child, process))
}
fn launch_cp(name: &str, classpath: &str) -> Result<(Fixture, Target)> {
    let (child, process) = start(name, classpath)?;
    let port = TcpListener::bind(("127.0.0.1", 0))?.local_addr()?.port();
    let pid = process.pid;
    let target = Target { pid, port }.attach()?;
    assert_eq!(connect(port)?, target);
    assert!(Target { pid: pid + 1, port }.verify().is_err());
    Ok((child, target))
}

#[test]
fn switch_between_two_jvms_without_tracking_ports() -> Result<()> {
    let (first, a) = launch("demo.StudioDemo")?;
    let (_second, second) = start("demo.StudioDemo", &env::var("ARTHAS_FOX_TEST_CP")?)?;
    let wrong = Target {
        pid: second.pid,
        port: a.port,
    };
    assert!(wrong.attach().is_err());
    assert_eq!(second.existing_target(Some(a.port))?, None);
    let b = second.attach_auto()?;
    assert_ne!(a.port, b.port);
    assert_eq!(b.pid, second.pid);
    // 从全新的进程列表找回两个同名 JVM，不依赖窗口缓存或默认端口。
    let fresh = processes()?;
    let original = fresh.iter().find(|p| p.pid == a.pid).unwrap();
    assert_eq!(original.existing_target(None)?, Some(a));
    assert_eq!(second.existing_target(Some(a.port))?, Some(b));
    assert_eq!(original.attach_auto()?, a);
    let stale = Process {
        name: "demo.Other".into(),
        ..second
    };
    assert!(stale.attach_auto().is_err());
    drop(first);
    assert!(original.existing_target(Some(a.port)).is_err());
    b.verify()?;
    Ok(())
}

#[test]
fn class_method_object_and_static_call() -> Result<()> {
    let (_child, t) = launch("demo.StudioDemo")?;
    let mut d: Draft = serde_json::from_str(include_str!("../examples/demo.json"))?;
    let classes = t.search("StudioDemo")?;
    let (_, hash) = classes.iter().find(|(n, _)| n == &d.class).unwrap();
    assert!(t.methods(&d.class, hash)?.iter().any(|m| m.name == "track"));
    assert_eq!(
        t.invoke(&d, hash, Output::Text)?,
        "@String[Local / JD123456]"
    );
    d.method = "echo".into();
    d.types = vec!["demo.StudioDemo$Request".into()];
    assert_eq!(t.template(&d.types[0], hash)?, json!({"logisticsNo":""}));
    d.args = json!({"logisticsNo":"测试 ' \" JD"});
    assert!(t.invoke(&d, hash, Output::Text)?.contains("测试 ' \" JD"));
    let output = t.detect_output(hash)?;
    assert_eq!(output, Output::Fastjson);
    let dto = Response::new(t.invoke(&d, hash, output)?, t.pid, output);
    assert_eq!(dto.data.as_ref(), Some(&d.args));
    d.method = "getCategoryBrands".into();
    d.types = vec!["java.lang.Integer".into(), "java.util.List".into()];
    d.args = json!([1, [30082]]);
    assert_eq!(t.invoke(&d, hash, Output::Text)?, "@String[1/30082]");
    d.args = json!([2, [30082, 30083]]);
    let categories = Response::new(t.invoke(&d, hash, output)?, t.pid, output);
    assert_eq!(categories.data, Some(json!("2/30082/30083")));
    d.args = json!([1, [i32::MIN, i32::MAX]]);
    assert_eq!(
        t.invoke(&d, hash, Output::Text)?,
        "@String[1/-2147483648/2147483647]"
    );
    d.args = json!([1, []]);
    assert_eq!(t.invoke(&d, hash, Output::Text)?, "@String[1]");
    d.mode = Mode::Static;
    d.method = "add".into();
    d.types = vec!["int".into(), "int".into()];
    d.args = json!([5, 8]);
    assert_eq!(t.invoke(&d, "", Output::Text)?, "@Integer[13]");
    let sum = Response::new(t.invoke(&d, hash, output)?, t.pid, output);
    assert_eq!(sum.data, Some(json!(13)));
    d.types[0] = "long".into();
    assert!(t.invoke(&d, hash, Output::Text).is_err());
    Ok(())
}

#[test]
fn ambiguous_instances_require_bean() -> Result<()> {
    let (_child, t) = launch("demo.StudioSpring")?;
    let mut d: Draft = serde_json::from_str(include_str!("../examples/demo.json"))?;
    let err = t.invoke(&d, "", Output::Text).unwrap_err();
    assert!(format!("{err:#}").contains("实例数量"), "{err:#}");
    let output = t.detect_output("")?;
    let err = t.invoke(&d, "", output).unwrap_err();
    assert!(format!("{err:#}").contains("实例数量"), "{err:#}");
    d.mode = Mode::Spring;
    d.bean = "studioDemo".into();
    assert_eq!(t.invoke(&d, "", Output::Text)?, "@String[Local / JD123456]");
    let response = Response::new(t.invoke(&d, "", output)?, t.pid, output);
    assert_eq!(response.data, Some(json!("Local / JD123456")));
    Ok(())
}

#[test]
fn service_options_overloads() -> Result<()> {
    let (_child, t) = launch("demo.StudioDemo")?;
    let mut d: Draft = serde_json::from_str(include_str!("../examples/demo.json"))?;
    d.method = "options".into();
    d.types.clear();
    d.args = json!([]);
    let hash = t.search(&d.class)?.remove(0).1;
    assert_eq!(t.invoke(&d, &hash, Output::Text)?, "@String[all]");
    let kind = t.detect_output(&hash)?;
    let response = Response::new(t.invoke(&d, &hash, kind)?, t.pid, kind);
    assert_eq!(response.data, Some(json!("all")));
    d.types = vec!["java.lang.String".into()];
    d.args = json!("JD");
    assert_eq!(t.invoke(&d, &hash, Output::Text)?, "@String[platform/JD]");
    d.method = "pick".into();
    assert_eq!(t.invoke(&d, &hash, Output::Text)?, "@String[string/JD]");
    d.args = json!(null);
    assert_eq!(t.invoke(&d, &hash, Output::Text)?, "@String[string/null]");
    d.types = vec!["java.lang.Integer".into()];
    assert_eq!(t.invoke(&d, &hash, Output::Text)?, "@String[integer/null]");
    d.args = json!(42);
    assert_eq!(t.invoke(&d, &hash, Output::Text)?, "@String[integer/42]");
    d.types = vec!["int".into()];
    assert!(
        t.invoke(&d, &hash, Output::Text)
            .unwrap_err()
            .to_string()
            .contains("没有匹配")
    );
    Ok(())
}

#[test]
fn json_output_is_one_invocation() -> Result<()> {
    let draft = include_str!("../examples/demo.json");
    let mut d: Draft = serde_json::from_str(draft)?;
    d.types.clear();
    d.args = json!([]);
    let cp = env::var("ARTHAS_FOX_TEST_CP")?;
    for (expected, lib) in [
        (Output::Fastjson, "fastjson-1."),
        (Output::Fastjson2, "fastjson2-"),
        (Output::Jackson, "jackson-"),
        (Output::Text, "no-serializer"),
    ] {
        let paths = env::split_paths(&cp)
            .filter(|p| p.is_dir() || p.file_name().unwrap().to_string_lossy().starts_with(lib));
        let classpath = env::join_paths(paths)?;
        let (_child, t) = launch_cp("demo.StudioDemo", classpath.to_str().unwrap())?;
        let hash = t.search(&d.class)?.remove(0).1;
        d.method = "report".into();
        if expected == Output::Text {
            let error = t.detect_output(&hash).unwrap_err();
            assert!(error.to_string().contains("业务方法未执行"), "{error:#}");
            assert!(t.invoke(&d, &hash, Output::Text)?.contains("@Integer[1]"));
            continue;
        }
        let kind = t.detect_output(&hash)?;
        assert_eq!(kind, expected);
        let raw = t.invoke(&d, &hash, kind)?;
        let response = Response::new(raw, t.pid, kind);
        let data = response.data.as_ref().unwrap();
        assert_eq!(data["calls"], 1);
        assert_eq!(data["data"]["list"][0]["id"], 9007199254740993_i64);
        assert_eq!(data["data"]["list"][0]["name"], "上海");
        assert_eq!(
            extract(data, "$.data.list[*].name")?,
            json!(["上海", "北京"])
        );
        let mut tree = Tree::build(data);
        tree.fold(data, None, true);
        tree.fold(data, None, false);
        assert_eq!(data["calls"], 1);
        d.method = "reportCalls".into();
        assert_eq!(t.invoke(&d, &hash, Output::Text)?, "@Integer[1]");
        d.method = "emptyResult".into();
        let empty = Response::new(t.invoke(&d, &hash, kind)?, t.pid, kind);
        assert_eq!(empty.data, Some(json!(null)));
    }
    Ok(())
}

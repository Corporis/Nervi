import Foundation
@main
struct HubProtocolTests {
 static func main() throws {
  let decoder=JSONDecoder();decoder.dateDecodingStrategy = .iso8601
  let data=try Data(contentsOf: URL(fileURLWithPath:"fixtures/hub-frame.json"))
  let frame=try decoder.decode(HubFrame.self,from:data)
  precondition(!frame.jobs.isEmpty)
  for job in frame.jobs { precondition(job.display != nil);precondition(job.status.rawValue == job.display!.status) }
  let old=Data("{\"jobs\":[]}".utf8)
  do { _ = try decoder.decode(HubFrame.self,from:old); fatalError("old protocol accepted") } catch {}
  var job=frame.jobs[0]
  let status=job.status
  job.outcome = .failure;job.health = .unresponsive
  precondition(job.status == status,"surface derived status from producer facets")
  precondition(frame.notifications.isEmpty)
  precondition(ActionService.terminalScript(device: "/dev/ttys006")?.contains("\"/dev/ttys006\"") == true)
  precondition(ActionService.terminalScript(device: "/dev/ttys006; beep") == nil)
  precondition(ActionService.terminalScript(device: "/tmp/ttys006") == nil)
  let blob={ (text:String) in Data(text.utf8) }
  let read={ (data:Data) in try! JSONSerialization.jsonObject(with:data) as! [String:AnyHashable] }
  let loaded=blob(#"{"hideWhenIdle":false,"notificationsPaused":false,"panelGroupMode":"priority"}"#)
  let mine=blob(#"{"hideWhenIdle":true,"notificationsPaused":false,"panelGroupMode":"priority"}"#)
  let theirs=blob(#"{"hideWhenIdle":false,"notificationsPaused":true,"panelGroupMode":"machine"}"#)
  let merged=read(SettingsBlob.merged(current:mine,baseline:loaded,stored:theirs))
  precondition(merged == ["hideWhenIdle":true,"notificationsPaused":true,"panelGroupMode":"machine"],"a stale process undid another's settings")
  precondition(read(SettingsBlob.merged(current:mine,baseline:nil,stored:theirs)) == read(mine))
  precondition(read(SettingsBlob.merged(current:mine,baseline:loaded,stored:nil)) == read(mine))
  precondition(read(SettingsBlob.merged(current:mine,baseline:loaded,stored:blob("{}"))) == read(mine),"a field missing on disk was dropped")
  precondition(!SettingsBlob.changed("panelGroupMode",current:mine,baseline:loaded))
  precondition(SettingsBlob.changed("hideWhenIdle",current:mine,baseline:loaded))
  precondition(SettingsBlob.changed("panelGroupMode",current:mine,baseline:nil))
  let resized=blob(#"{"hideWhenIdle":false,"notificationsPaused":false,"panelGroupMode":"priority","panelWidth":500}"#)
  precondition(PreviewOverride.replaced(current:resized,baseline:loaded) == [.panelWidth],"a write cleared a preview key it did not replace")
  precondition(PreviewOverride.replaced(current:mine,baseline:loaded).isEmpty)
  precondition(PreviewOverride.replaced(current:mine,baseline:nil) == PreviewOverride.allCases,"the first write absorbs every preview key")
  precondition(PreviewOverride.hasCompletedFirstRun.rawValue == "nerve.gpui.hasCompletedFirstRun")
  print("PASS settings blob merge keeps other processes' changes")
  print("PASS hub projection decoding, version rejection, and surface authority boundary")
 }
}

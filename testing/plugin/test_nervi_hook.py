"""Codex adapter tests; lifecycle semantics are tested in nervi-hub."""
import sys
sys.dont_write_bytecode = True
import importlib.util
from pathlib import Path
import unittest
from unittest.mock import patch, MagicMock

path = Path(__file__).resolve().parents[2] / "plugins/nervi/hooks/nervi.py"
spec = importlib.util.spec_from_file_location("nervi", path)
hook = importlib.util.module_from_spec(spec)
spec.loader.exec_module(hook)

class AdapterTests(unittest.TestCase):
    def test_terminal_identity_is_raw_and_optional(self):
        def ps(args, **_kwargs):
            pid = args[2]
            if pid == '10':
                return '20 ??\n'
            if pid == '20':
                return '1 ttys003\n'
            raise OSError()
        with patch.object(hook.sys, 'platform', 'darwin'), patch.object(hook, 'agent_pid', return_value=123), patch.object(hook.os, 'getpid', return_value=10), patch.object(hook.subprocess, 'check_output', side_effect=ps), patch.object(hook.socket, 'gethostname', return_value='Studio'):
            event = hook.enrich({'session_id':'a'})
            self.assertEqual(event['terminalHost'], 'studio')
            self.assertEqual(event['terminalName'], '/dev/ttys003')
        with patch.object(hook, 'agent_pid', return_value=123), patch.object(hook.subprocess, 'check_output', side_effect=OSError()):
            self.assertNotIn('terminalName', hook.enrich({}))
    def test_raw_event_and_metadata_only(self):
        payload = {"hook_event_name":"Stop", "session_id":"s", "background_tasks":[{"type":"shell"}]}
        socket = MagicMock()
        with patch.object(hook.socket, "create_connection", return_value=socket), patch.object(hook, "agent_pid", return_value=123):
            hook.forward(payload)
        sent = socket.__enter__.return_value.sendall.call_args.args[0]
        self.assertIn(b"POST /v1/hook?producer=codex", sent)
        self.assertIn(b'"session_id": "s"', sent)
        self.assertIn(b'"agentPid": 123', sent)
        self.assertNotIn(b'"jobs"', sent)
        self.assertNotIn("agentPid",payload)
    def test_invalid_json_is_fail_open(self):
        with patch.object(hook.json,"load",side_effect=ValueError("invalid")):
            self.assertEqual(hook.main(),0)
    def test_same_slot_for_new_session(self):
        with patch.object(hook,"agent_pid",return_value=123):
            self.assertEqual(hook.enrich({"session_id":"a"})["slotId"],hook.enrich({"session_id":"b"})["slotId"])
    def test_the_walk_passes_wrappers_to_the_agent(self):
        unix = {4: "3 bash", 3: "2 node", 2: "1 claude"}
        self.assertEqual(hook.walk_agent(4, lambda pid: unix.get(pid, "")), 3)
        table = hook.process_table("20 19 python.exe\r\n19 18 py.exe\r\n18 17 cmd.exe\r\n17 4 codex.exe\r\n")
        self.assertEqual(hook.walk_agent(19, lambda pid: table.get(pid, "")), 17)
        self.assertEqual(hook.walk_agent(19, lambda pid: ""), 19, "no table keeps the parent")
if __name__ == "__main__": unittest.main()

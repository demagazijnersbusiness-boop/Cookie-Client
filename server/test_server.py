import json, threading, unittest, urllib.request, urllib.error
from datetime import datetime, timezone
from server import Service, Fail, make_server, PLUS_PRICE


class Clock:
    t = datetime(2027, 3, 1, tzinfo=timezone.utc).timestamp()

    def __call__(self):
        return self.t


def service():
    clock = Clock()
    s = Service(":memory:", verify=lambda n, i: (n.lower().ljust(32, "0"), n), clock=clock, pass_always=False)
    return s, clock


def login(s, name):
    return s.login({"name": name, "serverId": s.challenge()["serverId"]})


def play(s, c, uuid, minutes):
    for _ in range(minutes):
        c.t += 60
        s.heartbeat(uuid, {"playing": True})


class ServiceTest(unittest.TestCase):
    def test_playing_earns_cookies_with_daily_cap(self):
        s, c = service()
        u = login(s, "Marlon")["me"]["uuid"]
        play(s, c, u, 31)
        self.assertEqual(s.me(u)["cookies"], 1)
        play(s, c, u, 400)
        self.assertEqual(s.me(u)["cookies"], 8)

    def test_spamming_earns_nothing(self):
        s, c = service()
        u = login(s, "Spam")["me"]["uuid"]
        for _ in range(500):
            s.heartbeat(u, {"playing": True})
        self.assertEqual(s.me(u)["minutes"], 0)

    def test_codes_plus_pass_and_badges(self):
        s, c = service()
        u = login(s, "Koek")["me"]["uuid"]
        with self.assertRaises(Fail):
            s.buy_plus(u)
        s.add_code("welcome", cookies=PLUS_PRICE, uses=5)
        self.assertEqual(s.redeem(u, {"code": "Welcome"})["cookies"], PLUS_PRICE)
        with self.assertRaises(Fail):
            s.redeem(u, {"code": "WELCOME"})
        self.assertTrue(s.buy_plus(u)["plus"])
        with self.assertRaises(Fail):
            s.claim(u, {"tier": 1, "track": "free"})
        play(s, c, u, 121)
        self.assertEqual(s.me(u)["pass"]["tier"], 1)
        s.claim(u, {"tier": 1, "track": "free"})
        s.claim(u, {"tier": 1, "track": "plus"})
        with self.assertRaises(Fail):
            s.claim(u, {"tier": 1, "track": "plus"})
        self.assertEqual(s.badges({"uuids": [u]})["badges"], {u: "plus"})
        c.t += 1000
        self.assertEqual(s.badges({"uuids": [u]})["badges"], {})

    def test_pass_is_closed_before_2027(self):
        s, c = service()
        c.t = datetime(2026, 12, 29, tzinfo=timezone.utc).timestamp()
        u = login(s, "Early")["me"]["uuid"]
        play(s, c, u, 10)
        self.assertEqual(s.me(u)["pass"]["xp"], 0)

    def test_friends_hide_server_until_accepted(self):
        s, c = service()
        a, b = login(s, "Ann")["me"]["uuid"], login(s, "Bob")["me"]["uuid"]
        s.add_friend(a, {"name": "bob"})
        c.t += 60
        s.heartbeat(a, {"playing": True, "server": "mc.example.net"})
        self.assertEqual(s.friends(b)["friends"][0]["server"], "")
        s.add_friend(b, {"name": "Ann"})
        self.assertEqual(s.friends(b)["friends"][0]["server"], "mc.example.net")

    def test_http(self):
        s, _ = service()
        server = make_server(s, "127.0.0.1", 0)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        url = f"http://127.0.0.1:{server.server_port}"

        def call(path, data=None, token=""):
            request = urllib.request.Request(url + path, json.dumps(data).encode() if data is not None else None,
                                             {"Authorization": "Bearer " + token})
            with urllib.request.urlopen(request) as reply:
                return json.load(reply)

        server_id = call("/v1/challenge", {})["serverId"]
        token = call("/v1/auth", {"name": "Web", "serverId": server_id})["token"]
        self.assertEqual(call("/v1/me", token=token)["name"], "Web")
        with self.assertRaises(urllib.error.HTTPError):
            call("/v1/me", token="wrong")
        server.shutdown()

    def test_only_own_challenges_log_in_once(self):
        s, c = service()
        with self.assertRaises(Fail):
            s.login({"name": "ItssCapy", "serverId": "c" * 40})
        server_id = s.challenge()["serverId"]
        s.login({"name": "Ann", "serverId": server_id})
        with self.assertRaises(Fail):
            s.login({"name": "Ann", "serverId": server_id})
        late = s.challenge()["serverId"]
        c.t += 61
        with self.assertRaises(Fail):
            s.login({"name": "Ann", "serverId": late})

    def test_roles_belong_to_the_first_account(self):
        clock = Clock()
        ids = {"next": "1" * 32}
        s = Service(":memory:", verify=lambda n, i: (ids["next"], n), clock=clock, pass_always=False)
        self.assertEqual(login(s, "ItssCapy")["me"]["role"], "owner")
        ids["next"] = "2" * 32
        self.assertEqual(login(s, "itsdka321")["me"]["role"], "mod")
        ids["next"] = "3" * 32
        self.assertEqual(login(s, "ItssCapy")["me"]["role"], "", "a new holder of the name gets nothing")
        ids["next"] = "1" * 32
        self.assertEqual(login(s, "Renamed")["me"]["role"], "owner")

    def test_staff_gives_and_announces(self):
        s, c = service()
        owner, mod, kid = (login(s, n)["me"]["uuid"] for n in ("ItssCapy", "itsdka321", "Koek"))
        for bad in (lambda: s.gift(kid, {"to": "Koek", "crystals": 5}), lambda: s.announce(kid, {"text": "hi"}),
                    lambda: s.clear_announcement(kid), lambda: s.gift(owner, {"to": "Koek", "crystals": -5}),
                    lambda: s.gift(owner, {"to": "Koek", "crystals": True}), lambda: s.gift(owner, {"to": "Koek"}),
                    lambda: s.gift(owner, {"to": "Nobody", "crystals": 5}),
                    lambda: s.gift(owner, {"everyone": True, "crystals": 5})):
            with self.assertRaises(Fail):
                bad()
        s.gift(mod, {"to": "koek", "crystals": 40, "plus_days": 3})
        self.assertEqual(s.me(kid)["cookies"], 40)
        self.assertTrue(s.me(kid)["plus"])
        self.assertEqual(s.news(kid)["gifts"][0]["by"], "itsdka321")
        play(s, c, kid, 1)
        self.assertEqual(s.gift(owner, {"everyone": True, "crystals": 1})["given_to"], 1)

        news = s.announce(owner, {"text": "  Event\n\u00a7ctonight!  "})
        self.assertEqual(news["announcement"]["text"], "Eventctonight!")
        self.assertNotIn("\u00a7", news["announcement"]["text"])
        self.assertEqual(s.news(kid)["announcement"]["role"], "owner")
        with self.assertRaises(Fail):
            s.announce(owner, {"text": "again"})
        with self.assertRaises(Fail):
            s.announce(mod, {"text": "x" * 121})
        s.clear_announcement(mod)
        self.assertIsNone(s.news(kid)["announcement"])
        c.t += 60
        s.announce(owner, {"text": "second"})
        c.t += 601
        self.assertIsNone(s.news(kid)["announcement"])


if __name__ == "__main__":
    unittest.main()

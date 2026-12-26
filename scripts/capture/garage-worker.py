#!/usr/bin/env python3
"""A matchmaker for one run of `garage-hand.ron`: it answers with the examples of `backend/contract`, no
location with a beacon to time, and every ticket starts a server that never comes.

    garage-worker.py <port>
"""
import json
import pathlib
import sys
from http.server import BaseHTTPRequestHandler, HTTPServer

CONTRACT = pathlib.Path(__file__).resolve().parents[2] / "backend/contract"
STARTING = 3  # Fixture: polls of one ticket answered so before it fails.
polls = 0


def example(name):
    return json.loads((CONTRACT / f"{name}.response.json").read_text())


class Worker(BaseHTTPRequestHandler):
    def answer(self, body):
        text = json.dumps(body).encode()
        self.send_response(200)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(text)))
        self.end_headers()
        self.wfile.write(text)

    def do_GET(self):
        body = example("locations")
        for continent in body["continents"]:
            for location in continent["locations"]:
                location["beacon"] = None
        self.answer(body)

    def do_POST(self):
        global polls
        self.rfile.read(int(self.headers["content-length"]))
        if self.path == "/v1/join":
            polls = 0
            self.answer(example("join"))
        else:
            polls += 1
            self.answer(example("ticket.starting" if polls <= STARTING else "ticket.failed"))


HTTPServer(("127.0.0.1", int(sys.argv[1])), Worker).serve_forever()

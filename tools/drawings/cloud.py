# This code is part of qrace.
#
# (C) Copyright Chalmers Next Labs AB 2026
#
# This code is licensed under the Apache License, Version 2.0. You may
# obtain a copy of this license in the LICENSE file in the root directory
# of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
#
# Any modifications or derivative works of this code must retain this
# copyright notice, and modified files need to carry a notice indicating
# that they have been altered from the originals.
"""The drawings of the cloud, of what runs on which computer, and of who may send a job."""

from drawing import Conversation, Drawing


def draw_cloud() -> Drawing:
    """Draws who connects to a cloud, and what it keeps."""
    drawing = Drawing(
        "cloud",
        "People in browsers, their programs and the runners of the chips all connect to the cloud. It keeps people, "
        "projects and jobs in a database, and circuits and results in files.",
        760,
        330,
    )
    browser = drawing.box(20, 30, 190, 56, "A browser", "signed in, by a provider", kind="other")
    program = drawing.box(20, 130, 190, 56, "A program", "with a token", kind="sdk")
    drawing.group(270, 16, 220, 298, "qrace-cloud")
    api = drawing.box(
        290, 52, 180, 134, "Pages and API", "who may do what,", "limits, bookings,", "requests, notices", kind="cloud"
    )
    database = drawing.box(290, 206, 180, 44, "The database", "people, projects, jobs")
    drawing.box(290, 258, 180, 44, "Files", "circuits and results")
    drawing.group(550, 16, 194, 104, "Beside one chip")
    first = drawing.box(566, 48, 162, 56, "qrace-runner", "and its chip", kind="runner")
    drawing.group(550, 134, 194, 104, "Beside another")
    second = drawing.box(566, 166, 162, 56, "qrace-runner", "and its chip", kind="runner")
    drawing.arrow([browser.point("right"), (290, 58)])
    drawing.arrow([program.point("right"), (290, 158)])
    drawing.arrow([first.point("left"), (470, 76)])
    drawing.arrow([second.point("left"), (518, 194), (518, 150), (470, 150)])
    drawing.arrow([api.point("bottom"), database.point("top")], is_double=True)
    drawing.text(647, 272, "Every arrow is a connection,")
    drawing.text(647, 290, "from the one who opens it")
    return drawing


def draw_machines() -> Drawing:
    """Draws what runs on which computer, in three set-ups."""
    drawing = Drawing(
        "machines",
        "On one laptop, the SDK, a runner and the simulated chip. In one laboratory, a computer beside the instruments "
        "with the runner, and the SDK on others with keys. With a cloud, qrace-cloud between programs and several runners.",
        760,
        560,
    )
    drawing.text(20, 30, "One laptop, to learn and to test", "name left")
    drawing.group(16, 42, 728, 98, "Your laptop")
    sdk = drawing.box(36, 74, 190, 52, "Your program", "with qrace-sdk", kind="sdk")
    runner = drawing.box(286, 74, 190, 52, "qrace-runner", "for this computer only", kind="runner")
    twin = drawing.box(536, 74, 190, 52, "qrace-twin", "a simulated chip", kind="control")
    drawing.arrow([sdk.point("right"), runner.point("left")])
    drawing.arrow([runner.point("right"), twin.point("left")])

    drawing.text(20, 184, "One laboratory, whose people have keys", "name left")
    sdk = drawing.box(36, 212, 190, 60, "Their computers", "with qrace-sdk", kind="sdk")
    drawing.group(270, 196, 474, 92, "The computer beside the instruments")
    runner = drawing.box(286, 226, 190, 52, "qrace-runner", "a service", kind="runner")
    cluster = drawing.box(536, 226, 190, 52, "Cluster and SPI rack", "on its network and a cable", kind="other")
    drawing.arrow([sdk.point("right"), (286, 242)], "keys", label_at=(250, 242))
    drawing.arrow([runner.point("right"), cluster.point("left")])

    drawing.text(20, 334, "A cloud, with accounts and several chips", "name left")
    sdk = drawing.box(36, 410, 160, 60, "Their computers", "with qrace-sdk", kind="sdk")
    cloud = drawing.box(276, 410, 190, 60, "qrace-cloud", "on the internet", kind="cloud")
    drawing.group(520, 346, 224, 90, "Beside one chip")
    first = drawing.box(536, 374, 190, 50, "qrace-runner", "and its chip", kind="runner")
    drawing.group(520, 450, 224, 90, "Beside another")
    second = drawing.box(536, 478, 190, 50, "qrace-runner", "and its chip", kind="runner")
    drawing.arrow([sdk.point("right"), cloud.point("left")], "tokens")
    drawing.arrow([first.point("left"), (494, 399), (494, 430), cloud.point("right", 0.33)])
    drawing.arrow([second.point("left"), (494, 503), (494, 450), cloud.point("right", 0.67)])
    drawing.text(320, 500, "The runners connect to it, and open no port")
    return drawing


def draw_access() -> list[Drawing]:
    """Draws the ways a job is let in: through a cloud, with the token of tergite-frontend, and with a key."""
    speakers = {"Your program": "sdk", "qrace-cloud": "cloud", "qrace-runner": "runner"}
    cloud = Conversation("access-by-cloud", "How a job goes through a cloud", speakers, 253, 8)
    cloud.say("qrace-runner", "qrace-cloud", "I connect, with my key")
    cloud.say("Your program", "qrace-cloud", "a new job, with my token")
    cloud.say("qrace-cloud", "Your program", "a token for this job alone", is_answer=True)
    cloud.say("Your program", "qrace-cloud", "the circuits, with that token")
    cloud.say("qrace-cloud", "qrace-runner", "the circuits, signed with my key")
    cloud.say("qrace-runner", "qrace-cloud", "it is done, and what it gave")
    cloud.say("Your program", "qrace-cloud", "is it done?")
    cloud.say("qrace-cloud", "Your program", "the results", is_answer=True)

    speakers = {"Your program": "sdk", "tergite-frontend": "other", "qrace-runner": "runner"}
    token = Conversation("access-by-token", "How a job is let in with the token of an account", speakers, 253, 8)
    token.say("Your program", "tergite-frontend", "a new job, with my app token")
    token.say("tergite-frontend", "qrace-runner", "a token for it, signed with my key")
    token.say("qrace-runner", "tergite-frontend", "the job's token", is_answer=True)
    token.say("tergite-frontend", "Your program", "where to send it, and its token", is_answer=True)
    token.say("Your program", "qrace-runner", "the circuits, with the job's token")
    token.say("qrace-runner", "tergite-frontend", "it is done, signed with my key")
    token.say("Your program", "tergite-frontend", "is it done?")
    token.say("tergite-frontend", "Your program", "the results", is_answer=True)

    speakers = {"Your program": "sdk", "qrace-runner": "runner"}
    key = Conversation("access-by-key", "How a job is let in with a registered key", speakers, 380, 6)
    key.note("Your program", "makes a pair of keys, and keeps the private one")
    key.note("qrace-runner", "its administrator registers the public one")
    key.say("Your program", "qrace-runner", "the circuits, each request signed with my private key")
    key.note("qrace-runner", "checks signature, time and network")
    key.say("Your program", "qrace-runner", "is it done?")
    key.say("qrace-runner", "Your program", "the results", is_answer=True)
    return [cloud.end(), token.end(), key.end()]

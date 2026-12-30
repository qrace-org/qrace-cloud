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
"""The drawings of the runner's pages."""

from drawing import Conversation, Drawing


def draw_runner() -> list[Drawing]:
    """Gives every drawing of the runner's pages."""
    return [
        _draw_processes(),
        _draw_job(),
        _draw_connections(),
        _draw_event(),
        _draw_kept_events(),
        _draw_stages(),
        _draw_worker_loop(),
        _draw_booking_rule(),
        _draw_wakeup(),
    ]


def _draw_processes() -> Drawing:
    """Draws the processes of the runner and what they reach."""
    drawing = Drawing(
        "runner",
        "The API takes jobs from the cloud and registered clients and keeps them in a database. A heavy worker for each device runs them on "
        "its instruments, and light workers make their results ready and tell the cloud.",
        760,
        400,
    )
    drawing.box(40, 20, 200, 54, "qrace-cloud", "if one shares the devices", kind="cloud")
    drawing.box(520, 20, 200, 54, "Registered clients", "send jobs themselves", kind="sdk")
    drawing.group(16, 130, 728, 176, "qrace-runner")
    heavy = drawing.box(40, 166, 180, 54, "Heavy worker", "one for each device", kind="runner")
    api = drawing.box(290, 166, 180, 54, "API", "HTTP, port 8010", kind="runner")
    light = drawing.box(540, 166, 180, 54, "Light workers", "for every device", kind="runner")
    drawing.box(110, 252, 610, 40, "The SQL database, and the files of each device")
    drawing.box(40, 340, 248, 48, "Clusters and SPI rack", "or their twin", kind="other")
    drawing.arrow([(620, 74), (620, 104), (430, 104), (430, 166)], "signed requests")
    drawing.arrow([(190, 74), (190, 104), (330, 104), (330, 166)], "signed requests", label_at=(262, 104))
    drawing.arrow([(80, 130), (80, 74)], "events")
    drawing.arrow([(72, 220), (72, 340)])
    for x in (160, api.center[0], light.center[0]):
        drawing.arrow([(x, heavy.point("bottom")[1]), (x, 252)], is_double=True)
    return drawing


def _draw_job() -> Drawing:
    """Draws a job's way from a program to its results."""
    speakers = {
        "Program": "sdk",
        "Cloud": "cloud",
        "API": "runner",
        "Database": "plain",
        "Heavy worker": "runner",
        "Light worker": "runner",
    }
    talk = Conversation("job", "How a job goes from a program to its results", speakers, 150, 14)
    talk.say("Program", "Cloud", "the circuits")
    talk.say("Cloud", "API", "POST /token")
    talk.say("API", "Cloud", "job token", is_answer=True)
    talk.say("Cloud", "API", "POST /jobs, the file")
    talk.say("API", "Database", "insert the job")
    talk.say("API", "Heavy worker", "wake up")
    talk.say("Heavy worker", "Database", "claim it")
    talk.note("Heavy worker", "compiles it, and estimates how long it takes")
    talk.say("Heavy worker", "Database", "claim it again")
    talk.note("Heavy worker", "runs it when the bookings allow, and saves the results")
    talk.say("Heavy worker", "Light worker", "wake up")
    talk.say("Light worker", "Database", "claim it")
    talk.note("Light worker", "turns points into counts")
    talk.say("Light worker", "Cloud", "job_updated, with the results")
    return talk.end()


def _draw_connections() -> Drawing:
    """Draws which process has a socket to the cloud."""
    drawing = Drawing(
        "connections",
        "Each process of the runner that serves the device loke has a socket of its own to the cloud.",
        760,
        290,
    )
    drawing.group(16, 16, 330, 260, "The processes that serve loke")
    cloud = drawing.box(560, 116, 180, 60, "The cloud", "/devices/ws/loke", kind="cloud")
    sockets = {
        "API": "opened on a switch",
        "Heavy worker": "opened at the start, kept",
        "Light worker 1": "opened at first results",
        "Light worker 2": "opened at first results",
    }
    for index, (process, socket) in enumerate(sockets.items()):
        box = drawing.box(40, 50 + 55 * index, 280, 46, process, "a CloudClient for loke", kind="runner")
        x, y = box.point("right")
        end = cloud.point("left", 0.2 + 0.2 * index)
        bend = 546 if index in (0, 3) else 530
        drawing.arrow([(x, y), (bend, y), (bend, end[1]), end], socket, label_at=(438, y))
    return drawing


def _draw_event() -> Drawing:
    """Draws an event that is sent again after its connection drops."""
    speakers = {"The runner's process": "runner", "The cloud": "cloud"}
    talk = Conversation("event", "How an event is sent again when the connection drops", speakers, 380, 9)
    talk.note("The runner's process", "sets when to give up")
    talk.say("The runner's process", "The cloud", "connect, if not connected, with a signed handshake")
    talk.say("The runner's process", "The cloud", "event {id: E1, …}")
    talk.say("The cloud", "The runner's process", "the reply: the connection drops", is_answer=True, is_lost=True)
    talk.note("The runner's process", "waits 1 s, then 2, 4, … before each new try")
    talk.say("The runner's process", "The cloud", "connect again")
    talk.say("The runner's process", "The cloud", "event {id: E1, …} again")
    talk.say("The cloud", "The runner's process", "{id: E1, status: success}", is_answer=True)
    talk.note("The runner's process", "returns the reply")
    return talk.end()


def _draw_kept_events() -> Drawing:
    """Draws events that wait in the database until the cloud can be reached."""
    speakers = {"Worker": "runner", "Table cloud_event": "plain", "The cloud": "cloud"}
    talk = Conversation("kept-events", "How events are kept while the cloud cannot be reached", speakers, 253, 11)
    talk.say("Worker", "The cloud", "job_updated (results): no connection", is_lost=True)
    talk.say("Worker", "Table cloud_event", "keep it")
    talk.say("Worker", "Table cloud_event", "keep job_updated (final), behind it")
    talk.note("Worker", "its next pass")
    talk.say("Worker", "Table cloud_event", "claim the oldest")
    talk.say("Worker", "The cloud", "job_updated (results), one attempt to connect")
    talk.say("The cloud", "Worker", "success", is_answer=True)
    talk.say("Worker", "Table cloud_event", "delete it, claim the next")
    talk.say("Worker", "The cloud", "job_updated (final)")
    talk.say("The cloud", "Worker", "success", is_answer=True)
    talk.say("Worker", "Table cloud_event", "delete it")
    return talk.end()


def _draw_stages() -> Drawing:
    """Draws the stages of a job."""
    drawing = Drawing(
        "stages",
        "A job goes from PRE_PROC_Q through PRE_PROC_W, EXEC_Q, EXEC_W, PST_PROC_Q and PST_PROC_W to FINAL_W. An error or "
        "a timeout at a working step fails it.",
        760,
        372,
    )
    heavy = "a heavy worker claims it"
    rows = [
        (40, "PRE_PROC_Q", "sent with POST /jobs", heavy, "PRE_PROC_W", "is compiled and timed"),
        (130, "EXEC_Q", "waits for the booking rule", heavy, "EXEC_W", "runs on the instruments"),
        (220, "PST_PROC_Q", "has its results' file", "a light worker claims it", "PST_PROC_W", "gets its counts"),
    ]
    failed = drawing.box(610, 130, 134, 56, "failed", "the cloud is told", kind="other")
    working = []
    previous = None
    for y, queued_name, queued_line, claim, working_name, working_line in rows:
        queued = drawing.box(16, y, 190, 56, queued_name, queued_line, kind="plain")
        current = drawing.box(380, y, 180, 56, working_name, working_line, kind="runner")
        drawing.arrow([queued.point("right"), current.point("left")], claim)
        if previous:
            x = previous.center[0]
            drawing.arrow([(x, y - 34), (x, y - 17), (111, y - 17), (111, y)])
        previous = current
        working.append(current)
    final = drawing.box(380, 304, 180, 52, "FINAL_W", "the cloud has all of it", kind="runner")
    drawing.arrow([working[2].point("bottom"), final.point("top")])
    drawing.arrow([working[0].point("right"), (677, 68), failed.point("top")], "error or timeout", label_at=(640, 54))
    drawing.arrow([working[1].point("right"), failed.point("left")])
    drawing.arrow([working[2].point("right"), (677, 248), failed.point("bottom")])
    return drawing


def _draw_worker_loop() -> Drawing:
    """Draws what a worker looks for, in turn."""
    drawing = Drawing(
        "worker-loop",
        "For each device in turn a worker sends the kept events and fails overdue jobs, then takes the first of these: a job "
        "to postprocess, one to execute, one to preprocess, a recalibration. With nothing to do anywhere, it waits.",
        760,
        560,
    )
    drawing.group(16, 16, 520, 456, "For each device, from the one after the last that ran something")
    steps = [
        ("Send the cloud the device's kept events", "a heavy worker reconnects it if the cloud dropped it", "plain"),
        ("Fail the jobs of workers that died", "their stage is older than its timeout", "plain"),
        ("Postprocess the oldest PST_PROC_Q job", "a light worker only", "runner"),
        (
            "Execute the EXEC_Q job the booking rule picks",
            "a heavy worker only, of a device not switched off",
            "runner",
        ),
        ("Preprocess the oldest PRE_PROC_Q job", "the same", "runner"),
        ("Start the earliest recalibration that is due", "the same", "runner"),
    ]
    previous = None
    for index, (name, line, kind) in enumerate(steps):
        box = drawing.box(40, 50 + 70 * index, 400, 48, name, line, kind=kind)
        if previous:
            is_search = index > 2
            label = ("none",) if is_search else ()
            drawing.arrow(
                [previous.point("bottom"), box.point("top")], *label, label_at=(270, box.y - 11), on_group=True
            )
        if kind == "runner":
            x, y = box.point("right")
            drawing.parts.append(f'<path class="line" d="M{x:g} {y:g} L650 {y:g}"/>')
        previous = box
    again = drawing.box(560, 60, 184, 56, "The next pass", "one was found and done", kind="other")
    drawing.arrow([(650, 424), (650, 116)])
    wait = drawing.box(120, 498, 300, 48, "Wait for a wake-up, or the timeout", "no device had work", kind="other")
    drawing.arrow([(270, 472), wait.point("top")])
    drawing.arrow([wait.point("right"), (720, 522), (720, 116)])
    drawing.arrow([again.point("left"), (536, 88)])
    return drawing


def _draw_booking_rule() -> Drawing:
    """Draws which job a heavy worker executes next."""
    drawing = Drawing(
        "booking-rule",
        "In an active booking the booker's oldest job that fits runs. If there is none, others' jobs run only once the booker "
        "has been idle long enough. Before the next booking, only jobs that end before it run.",
        760,
        500,
    )
    active = drawing.box(230, 16, 300, 44, "Is a booking active now?", kind="other")
    fits = drawing.box(
        20,
        100,
        330,
        62,
        "Has the booker a job that fits",
        "in the time left, and is not",
        "marked force_normal_queue?",
        kind="other",
    )
    booker = drawing.box(450, 106, 270, 50, "Run the booker's oldest such job", kind="runner")
    idle = drawing.box(
        20, 214, 330, 48, "Has the booker been idle for long?", "QRACE_RUNNER_MAX_IDLE_TIME", kind="other"
    )
    drawing.box(20, 316, 200, 48, "Run nothing", kind="runner")
    coming = drawing.box(450, 214, 270, 48, "Is a booking coming?", kind="other")
    drawing.box(250, 420, 260, 60, "Run anyone's oldest job", "that ends before the booking", kind="runner")
    drawing.box(540, 420, 200, 60, "Run the oldest job", "of anyone", kind="runner")
    drawing.arrow([active.point("left"), (120, 38), (120, 100)], "yes", label_at=(120, 70))
    drawing.arrow([active.point("right"), (744, 38), (744, 238), coming.point("right")], "no", label_at=(744, 70))
    drawing.arrow([fits.point("right"), booker.point("left")], "yes")
    drawing.arrow([fits.point("bottom"), idle.point("top")], "no")
    drawing.arrow([idle.point("right"), coming.point("left")], "yes")
    drawing.arrow([(120, 262), (120, 316)], "no")
    drawing.arrow([(490, 262), (490, 420)], "yes")
    drawing.arrow([(640, 262), (640, 420)], "no")
    return drawing


def _draw_wakeup() -> Drawing:
    """Draws how the API and the workers wake each other."""
    speakers = {"API": "runner", "Folder wakeups/": "plain", "Heavy worker": "runner", "Light worker": "runner"}
    talk = Conversation("wakeup", "How the API and the workers wake each other", speakers, 200, 10)
    talk.say("Heavy worker", "Folder wakeups/", "write heavy-PID.port")
    talk.say("Light worker", "Folder wakeups/", "write light-PID.port")
    talk.note("Heavy worker", "has nothing to claim, and waits")
    talk.note("API", "commits the new job")
    talk.say("API", "Folder wakeups/", "read heavy-*.port")
    talk.say("API", "Heavy worker", "an empty datagram")
    talk.note("Heavy worker", "claims, preprocesses, claims, executes")
    talk.say("Heavy worker", "Folder wakeups/", "read light-*.port")
    talk.say("Heavy worker", "Light worker", "an empty datagram")
    talk.note("Light worker", "claims, postprocesses")
    return talk.end()

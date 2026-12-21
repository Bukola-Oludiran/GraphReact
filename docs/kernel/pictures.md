# Design in pictures

19 November 2026. Exported from the design doc.

Three drawings of the ideas in target.md that are easiest to get wrong from text: how the scheduler changes, what one activation does, and what pauses during a structural change.

## The scheduler

Today's scheduler works in rounds, close to the Pregel model; the target gives each node its own mailbox, which is the actor model.

![Rounds run one node at a time; actors run many](img/scheduler.png)

In the top half, everything shares one queue and one loop, so one slow message handler stalls all the others. That matches the PCBPnR daemon freezing for 14 minutes on 18 November, though the cause of that freeze was not confirmed from the code. Effect dispatch has the same shape today: adapters are awaited one at a time. In the bottom half, the highlighted nodes are running at the same moment on different workers, and B's long step holds up only B's own mail.

## One activation

A node never waits on outside work: it records a request, finishes, and handles the answer later as a separate message.

![A node asks for outside work and is free until the answer returns](img/activation.png)

Step 3 is the only moment anything becomes permanent, which is why a crash on either side of it is safe. The adapter in step 4 is whatever the host registered under that name; the runtime itself knows nothing about models.

## A structural change

Adding a reviewer between two nodes holds the mail of those two nodes for a moment and leaves every other node running.

![A change pauses only the nodes it touches](img/structural-change.png)

The amber boxes are the only nodes affected. Each finishes the activation it is in, its mailbox is held while one record is written to the log, and then its mail flows again under the new version. The reviewer does nothing on being added; it acts when the first piece of work reaches it. Today's scheduler has no equivalent of the middle panel, because it can only change structure when the whole system is idle.

----------------------------- MODULE JointHandoff -----------------------------
EXTENDS Integers, Naturals, TLC

(***************************************************************************)
(* Bounded composition model for a portable vISA handoff, a durable       *)
(* ownership decision, and a Nexus-style local effect-closure boundary.    *)
(* This model owns only the joint handshake. It does not model either      *)
(* upstream implementation or claim production refinement.                 *)
(***************************************************************************)

CONSTANTS EnableCrash, EnableMessageLoss, EnableRollback, MaxSourceVersion

ASSUME /\ EnableCrash \in BOOLEAN
       /\ EnableMessageLoss \in BOOLEAN
       /\ EnableRollback \in BOOLEAN
       /\ MaxSourceVersion \in Nat
       /\ MaxSourceVersion >= 2

Destinations == {"DestinationA", "DestinationB"}
Owners == {"Source"} \cup Destinations
Phases == {
    "OwnedSource", "Intent", "Freezing", "FreezeReady", "FrozenBlocked",
    "DestinationPrepared", "PreparedFrozen", "AbortDecided", "CommitDecided",
    "SourceThawed", "ClosureRetained", "SourceClosed", "DestinationActive"
}
Decisions == {"Unknown", "Abort", "Commit"}
SourceAuthorities == {"Active", "Frozen", "Closed"}
DestinationAuthorities == {"Absent", "Prepared", "Active"}
Gates == {"Open", "Closed"}

VARIABLES
    phase,
    owner,
    ownerEpoch,
    selectedDestination,
    decision,
    observedDecision,
    sourceAuthority,
    destinationAuthority,
    gate,
    freezeGeneration,
    sourceVersion,
    snapshotVersion,
    effectCommits,
    frozenEffectCommits,
    blocker,
    quiesced,
    destinationReady,
    closureRevision,
    sourceUp,
    destinationUp,
    serviceUp,
    coordinatorUp,
    bindingEpoch

vars == <<
    phase, owner, ownerEpoch, selectedDestination, decision, observedDecision,
    sourceAuthority, destinationAuthority, gate, freezeGeneration,
    sourceVersion, snapshotVersion, effectCommits, frozenEffectCommits,
    blocker, quiesced, destinationReady, closureRevision, sourceUp,
    destinationUp, serviceUp, coordinatorUp, bindingEpoch
>>

Init ==
    /\ phase = "OwnedSource"
    /\ owner = "Source"
    /\ ownerEpoch = 1
    /\ selectedDestination = "None"
    /\ decision = "Unknown"
    /\ observedDecision = "Unknown"
    /\ sourceAuthority = "Active"
    /\ destinationAuthority = "Absent"
    /\ gate = "Open"
    /\ freezeGeneration = 0
    /\ sourceVersion = 1
    /\ snapshotVersion = 0
    /\ effectCommits = 0
    /\ frozenEffectCommits = 0
    /\ blocker = FALSE
    /\ quiesced = FALSE
    /\ destinationReady = FALSE
    /\ closureRevision = 0
    /\ sourceUp = TRUE
    /\ destinationUp = TRUE
    /\ serviceUp = TRUE
    /\ coordinatorUp = TRUE
    /\ bindingEpoch = 1

SourcePublish ==
    /\ sourceUp
    /\ sourceAuthority = "Active"
    /\ gate = "Open"
    /\ sourceVersion < MaxSourceVersion
    /\ sourceVersion' = sourceVersion + 1
    /\ UNCHANGED <<
        phase, owner, ownerEpoch, selectedDestination, decision,
        observedDecision, sourceAuthority, destinationAuthority, gate,
        freezeGeneration, snapshotVersion, effectCommits,
        frozenEffectCommits, blocker, quiesced, destinationReady,
        closureRevision, sourceUp, destinationUp, serviceUp, coordinatorUp,
        bindingEpoch
        >>

CommitEffect ==
    /\ sourceUp
    /\ serviceUp
    /\ sourceAuthority = "Active"
    /\ gate = "Open"
    /\ effectCommits = 0
    /\ effectCommits' = 1
    /\ UNCHANGED <<
        phase, owner, ownerEpoch, selectedDestination, decision,
        observedDecision, sourceAuthority, destinationAuthority, gate,
        freezeGeneration, sourceVersion, snapshotVersion,
        frozenEffectCommits, blocker, quiesced, destinationReady,
        closureRevision, sourceUp, destinationUp, serviceUp, coordinatorUp,
        bindingEpoch
        >>

MarkBlocker ==
    /\ gate = "Open"
    /\ effectCommits = 1
    /\ ~blocker
    /\ blocker' = TRUE
    /\ UNCHANGED <<
        phase, owner, ownerEpoch, selectedDestination, decision,
        observedDecision, sourceAuthority, destinationAuthority, gate,
        freezeGeneration, sourceVersion, snapshotVersion, effectCommits,
        frozenEffectCommits, quiesced, destinationReady, closureRevision,
        sourceUp, destinationUp, serviceUp, coordinatorUp, bindingEpoch
        >>

PrepareIntent ==
    \E destination \in Destinations :
        /\ coordinatorUp
        /\ phase = "OwnedSource"
        /\ owner = "Source"
        /\ sourceAuthority = "Active"
        /\ gate = "Open"
        /\ phase' = "Intent"
        /\ selectedDestination' = destination
        /\ decision' = "Unknown"
        /\ observedDecision' = "Unknown"
        /\ destinationAuthority' = "Absent"
        /\ destinationReady' = FALSE
        /\ quiesced' = FALSE
        /\ UNCHANGED <<
            owner, ownerEpoch, sourceAuthority, gate, freezeGeneration,
            sourceVersion, snapshotVersion, effectCommits,
            frozenEffectCommits, blocker, closureRevision, sourceUp,
            destinationUp, serviceUp, coordinatorUp, bindingEpoch
            >>

BeginFreeze ==
    /\ coordinatorUp
    /\ phase = "Intent"
    /\ owner = "Source"
    /\ sourceAuthority = "Active"
    /\ phase' = "Freezing"
    /\ sourceAuthority' = "Frozen"
    /\ gate' = "Closed"
    /\ freezeGeneration' = freezeGeneration + 1
    /\ snapshotVersion' = sourceVersion
    /\ frozenEffectCommits' = effectCommits
    /\ UNCHANGED <<
        owner, ownerEpoch, selectedDestination, decision, observedDecision,
        destinationAuthority, sourceVersion, effectCommits, blocker,
        quiesced, destinationReady, closureRevision, sourceUp, destinationUp,
        serviceUp, coordinatorUp, bindingEpoch
        >>

QuiesceCommitted ==
    /\ phase = "Freezing"
    /\ ~blocker
    /\ ~quiesced
    /\ quiesced' = TRUE
    /\ UNCHANGED <<
        phase, owner, ownerEpoch, selectedDestination, decision,
        observedDecision, sourceAuthority, destinationAuthority, gate,
        freezeGeneration, sourceVersion, snapshotVersion, effectCommits,
        frozenEffectCommits, blocker, destinationReady, closureRevision,
        sourceUp, destinationUp, serviceUp, coordinatorUp, bindingEpoch
        >>

IssueFreezeReady ==
    /\ phase = "Freezing"
    /\ ~blocker
    /\ quiesced
    /\ phase' = "FreezeReady"
    /\ UNCHANGED <<
        owner, ownerEpoch, selectedDestination, decision, observedDecision,
        sourceAuthority, destinationAuthority, gate, freezeGeneration,
        sourceVersion, snapshotVersion, effectCommits,
        frozenEffectCommits, blocker, quiesced, destinationReady,
        closureRevision, sourceUp, destinationUp, serviceUp, coordinatorUp,
        bindingEpoch
        >>

IssueFrozenBlocked ==
    /\ phase = "Freezing"
    /\ blocker
    /\ phase' = "FrozenBlocked"
    /\ UNCHANGED <<
        owner, ownerEpoch, selectedDestination, decision, observedDecision,
        sourceAuthority, destinationAuthority, gate, freezeGeneration,
        sourceVersion, snapshotVersion, effectCommits,
        frozenEffectCommits, blocker, quiesced, destinationReady,
        closureRevision, sourceUp, destinationUp, serviceUp, coordinatorUp,
        bindingEpoch
        >>

PrepareDestination ==
    /\ destinationUp
    /\ phase = "FreezeReady"
    /\ phase' = "DestinationPrepared"
    /\ destinationAuthority' = "Prepared"
    /\ destinationReady' = TRUE
    /\ UNCHANGED <<
        owner, ownerEpoch, selectedDestination, decision, observedDecision,
        sourceAuthority, gate, freezeGeneration, sourceVersion,
        snapshotVersion, effectCommits, frozenEffectCommits, blocker,
        quiesced, closureRevision, sourceUp, destinationUp, serviceUp,
        coordinatorUp, bindingEpoch
        >>

SealPrepared ==
    /\ coordinatorUp
    /\ phase = "DestinationPrepared"
    /\ destinationReady
    /\ quiesced
    /\ ~blocker
    /\ phase' = "PreparedFrozen"
    /\ UNCHANGED <<
        owner, ownerEpoch, selectedDestination, decision, observedDecision,
        sourceAuthority, destinationAuthority, gate, freezeGeneration,
        sourceVersion, snapshotVersion, effectCommits,
        frozenEffectCommits, blocker, quiesced, destinationReady,
        closureRevision, sourceUp, destinationUp, serviceUp, coordinatorUp,
        bindingEpoch
        >>

DecideAbort ==
    /\ coordinatorUp
    /\ decision = "Unknown"
    /\ phase \in {"Intent", "Freezing", "FreezeReady", "FrozenBlocked",
                 "DestinationPrepared", "PreparedFrozen"}
    /\ phase' = "AbortDecided"
    /\ decision' = "Abort"
    /\ observedDecision' = "Unknown"
    /\ destinationAuthority' = "Absent"
    \* Preserve a rollback-countermodel witness only when the aborted record
    \* was actually sealed, rather than merely destination-prepared.
    /\ destinationReady' = (phase = "PreparedFrozen")
    /\ UNCHANGED <<
        owner, ownerEpoch, selectedDestination, sourceAuthority, gate,
        freezeGeneration, sourceVersion, snapshotVersion, effectCommits,
        frozenEffectCommits, blocker, quiesced,
        closureRevision, sourceUp, destinationUp, serviceUp, coordinatorUp,
        bindingEpoch
        >>

DecideCommit ==
    /\ coordinatorUp
    /\ phase = "PreparedFrozen"
    /\ decision = "Unknown"
    /\ ~blocker
    /\ destinationReady
    /\ quiesced
    /\ phase' = "CommitDecided"
    /\ decision' = "Commit"
    /\ observedDecision' = "Unknown"
    /\ owner' = selectedDestination
    /\ ownerEpoch' = ownerEpoch + 1
    /\ UNCHANGED <<
        selectedDestination, sourceAuthority, destinationAuthority, gate,
        freezeGeneration, sourceVersion, snapshotVersion, effectCommits,
        frozenEffectCommits, blocker, quiesced, destinationReady,
        closureRevision, sourceUp, destinationUp, serviceUp, coordinatorUp,
        bindingEpoch
        >>

DeliverDecision ==
    /\ decision \in {"Abort", "Commit"}
    /\ observedDecision # decision
    /\ observedDecision' = decision
    /\ UNCHANGED <<
        phase, owner, ownerEpoch, selectedDestination, decision,
        sourceAuthority, destinationAuthority, gate, freezeGeneration,
        sourceVersion, snapshotVersion, effectCommits,
        frozenEffectCommits, blocker, quiesced, destinationReady,
        closureRevision, sourceUp, destinationUp, serviceUp, coordinatorUp,
        bindingEpoch
        >>

LoseDecisionAck ==
    /\ EnableMessageLoss
    /\ decision \in {"Abort", "Commit"}
    /\ observedDecision = decision
    /\ observedDecision' = "Unknown"
    /\ UNCHANGED <<
        phase, owner, ownerEpoch, selectedDestination, decision,
        sourceAuthority, destinationAuthority, gate, freezeGeneration,
        sourceVersion, snapshotVersion, effectCommits,
        frozenEffectCommits, blocker, quiesced, destinationReady,
        closureRevision, sourceUp, destinationUp, serviceUp, coordinatorUp,
        bindingEpoch
        >>

ThawSource ==
    /\ sourceUp
    /\ phase = "AbortDecided"
    /\ observedDecision = "Abort"
    /\ phase' = "SourceThawed"
    /\ sourceAuthority' = "Active"
    /\ gate' = "Open"
    /\ destinationAuthority' = "Absent"
    /\ UNCHANGED <<
        owner, ownerEpoch, selectedDestination, decision, observedDecision,
        freezeGeneration, sourceVersion, snapshotVersion, effectCommits,
        frozenEffectCommits, blocker, quiesced, destinationReady,
        closureRevision, sourceUp, destinationUp, serviceUp, coordinatorUp,
        bindingEpoch
        >>

CloseSource ==
    /\ sourceUp
    /\ phase = "CommitDecided"
    /\ observedDecision = "Commit"
    /\ phase' = "SourceClosed"
    /\ sourceAuthority' = "Closed"
    /\ closureRevision' = closureRevision + 1
    /\ UNCHANGED <<
        owner, ownerEpoch, selectedDestination, decision, observedDecision,
        destinationAuthority, gate, freezeGeneration, sourceVersion,
        snapshotVersion, effectCommits, frozenEffectCommits, blocker,
        quiesced, destinationReady, sourceUp, destinationUp, serviceUp,
        coordinatorUp, bindingEpoch
        >>

RetainClosure ==
    /\ sourceUp
    /\ phase = "CommitDecided"
    /\ observedDecision = "Commit"
    /\ phase' = "ClosureRetained"
    /\ closureRevision' = closureRevision + 1
    /\ UNCHANGED <<
        owner, ownerEpoch, selectedDestination, decision, observedDecision,
        sourceAuthority, destinationAuthority, gate, freezeGeneration,
        sourceVersion, snapshotVersion, effectCommits, frozenEffectCommits,
        blocker, quiesced, destinationReady, sourceUp, destinationUp,
        serviceUp, coordinatorUp, bindingEpoch
        >>

ResolveRetainedClosure ==
    /\ sourceUp
    /\ phase = "ClosureRetained"
    /\ observedDecision = "Commit"
    /\ phase' = "SourceClosed"
    /\ sourceAuthority' = "Closed"
    /\ closureRevision' = closureRevision + 1
    /\ UNCHANGED <<
        owner, ownerEpoch, selectedDestination, decision, observedDecision,
        destinationAuthority, gate, freezeGeneration, sourceVersion,
        snapshotVersion, effectCommits, frozenEffectCommits, blocker,
        quiesced, destinationReady, sourceUp, destinationUp, serviceUp,
        coordinatorUp, bindingEpoch
        >>

ActivateDestination ==
    /\ destinationUp
    /\ phase = "SourceClosed"
    /\ decision = "Commit"
    /\ sourceAuthority = "Closed"
    /\ closureRevision > 0
    /\ phase' = "DestinationActive"
    /\ destinationAuthority' = "Active"
    /\ UNCHANGED <<
        owner, ownerEpoch, selectedDestination, decision, observedDecision,
        sourceAuthority, gate, freezeGeneration, sourceVersion,
        snapshotVersion, effectCommits, frozenEffectCommits, blocker,
        quiesced, destinationReady, closureRevision, sourceUp,
        destinationUp, serviceUp, coordinatorUp, bindingEpoch
        >>

CrashSource ==
    /\ EnableCrash
    /\ sourceUp
    /\ sourceUp' = FALSE
    /\ UNCHANGED <<
        phase, owner, ownerEpoch, selectedDestination, decision,
        observedDecision, sourceAuthority, destinationAuthority, gate,
        freezeGeneration, sourceVersion, snapshotVersion, effectCommits,
        frozenEffectCommits, blocker, quiesced, destinationReady,
        closureRevision, destinationUp, serviceUp, coordinatorUp, bindingEpoch
        >>

RecoverSource ==
    /\ EnableCrash
    /\ ~sourceUp
    /\ sourceUp' = TRUE
    /\ UNCHANGED <<
        phase, owner, ownerEpoch, selectedDestination, decision,
        observedDecision, sourceAuthority, destinationAuthority, gate,
        freezeGeneration, sourceVersion, snapshotVersion, effectCommits,
        frozenEffectCommits, blocker, quiesced, destinationReady,
        closureRevision, destinationUp, serviceUp, coordinatorUp, bindingEpoch
        >>

CrashDestination ==
    /\ EnableCrash
    /\ destinationUp
    /\ destinationUp' = FALSE
    /\ UNCHANGED <<
        phase, owner, ownerEpoch, selectedDestination, decision,
        observedDecision, sourceAuthority, destinationAuthority, gate,
        freezeGeneration, sourceVersion, snapshotVersion, effectCommits,
        frozenEffectCommits, blocker, quiesced, destinationReady,
        closureRevision, sourceUp, serviceUp, coordinatorUp, bindingEpoch
        >>

RecoverDestination ==
    /\ EnableCrash
    /\ ~destinationUp
    /\ destinationUp' = TRUE
    /\ UNCHANGED <<
        phase, owner, ownerEpoch, selectedDestination, decision,
        observedDecision, sourceAuthority, destinationAuthority, gate,
        freezeGeneration, sourceVersion, snapshotVersion, effectCommits,
        frozenEffectCommits, blocker, quiesced, destinationReady,
        closureRevision, sourceUp, serviceUp, coordinatorUp, bindingEpoch
        >>

CrashService ==
    /\ EnableCrash
    /\ serviceUp
    /\ bindingEpoch = 1
    /\ serviceUp' = FALSE
    /\ bindingEpoch' = 2
    /\ UNCHANGED <<
        phase, owner, ownerEpoch, selectedDestination, decision,
        observedDecision, sourceAuthority, destinationAuthority, gate,
        freezeGeneration, sourceVersion, snapshotVersion, effectCommits,
        frozenEffectCommits, blocker, quiesced, destinationReady,
        closureRevision, sourceUp, destinationUp, coordinatorUp
        >>

RecoverService ==
    /\ EnableCrash
    /\ ~serviceUp
    /\ serviceUp' = TRUE
    /\ UNCHANGED <<
        phase, owner, ownerEpoch, selectedDestination, decision,
        observedDecision, sourceAuthority, destinationAuthority, gate,
        freezeGeneration, sourceVersion, snapshotVersion, effectCommits,
        frozenEffectCommits, blocker, quiesced, destinationReady,
        closureRevision, sourceUp, destinationUp, coordinatorUp, bindingEpoch
        >>

CrashCoordinator ==
    /\ EnableCrash
    /\ coordinatorUp
    /\ coordinatorUp' = FALSE
    /\ UNCHANGED <<
        phase, owner, ownerEpoch, selectedDestination, decision,
        observedDecision, sourceAuthority, destinationAuthority, gate,
        freezeGeneration, sourceVersion, snapshotVersion, effectCommits,
        frozenEffectCommits, blocker, quiesced, destinationReady,
        closureRevision, sourceUp, destinationUp, serviceUp, bindingEpoch
        >>

RecoverCoordinator ==
    /\ EnableCrash
    /\ ~coordinatorUp
    /\ coordinatorUp' = TRUE
    /\ UNCHANGED <<
        phase, owner, ownerEpoch, selectedDestination, decision,
        observedDecision, sourceAuthority, destinationAuthority, gate,
        freezeGeneration, sourceVersion, snapshotVersion, effectCommits,
        frozenEffectCommits, blocker, quiesced, destinationReady,
        closureRevision, sourceUp, destinationUp, serviceUp, bindingEpoch
        >>

(***************************************************************************)
(* This action is deliberately disabled in the accepted safety model. It   *)
(* reconstructs an old Prepared record after an AbortReceipt was consumed. *)
(* The counterexample configuration demonstrates the stale-snapshot fork.  *)
(***************************************************************************)
RollbackPrepared ==
    /\ EnableRollback
    /\ phase = "SourceThawed"
    /\ decision = "Abort"
    /\ freezeGeneration = 1
    /\ snapshotVersion > 0
    /\ destinationReady
    /\ quiesced
    /\ sourceVersion > snapshotVersion
    /\ phase' = "PreparedFrozen"
    /\ decision' = "Unknown"
    /\ observedDecision' = "Unknown"
    /\ sourceAuthority' = "Frozen"
    /\ destinationAuthority' = "Prepared"
    /\ gate' = "Closed"
    /\ destinationReady' = TRUE
    /\ quiesced' = TRUE
    /\ UNCHANGED <<
        owner, ownerEpoch, selectedDestination, freezeGeneration,
        sourceVersion, snapshotVersion, effectCommits,
        frozenEffectCommits, blocker, closureRevision, sourceUp,
        destinationUp, serviceUp, coordinatorUp, bindingEpoch
        >>

Next ==
    \/ SourcePublish
    \/ CommitEffect
    \/ MarkBlocker
    \/ PrepareIntent
    \/ BeginFreeze
    \/ QuiesceCommitted
    \/ IssueFreezeReady
    \/ IssueFrozenBlocked
    \/ PrepareDestination
    \/ SealPrepared
    \/ DecideAbort
    \/ DecideCommit
    \/ DeliverDecision
    \/ LoseDecisionAck
    \/ ThawSource
    \/ CloseSource
    \/ RetainClosure
    \/ ResolveRetainedClosure
    \/ ActivateDestination
    \/ CrashSource
    \/ RecoverSource
    \/ CrashDestination
    \/ RecoverDestination
    \/ CrashService
    \/ RecoverService
    \/ CrashCoordinator
    \/ RecoverCoordinator
    \/ RollbackPrepared

Spec ==
    /\ Init
    /\ [][Next]_vars
    /\ WF_vars(DeliverDecision)
    /\ WF_vars(ThawSource)
    /\ WF_vars(CloseSource)
    /\ WF_vars(ResolveRetainedClosure)
    /\ WF_vars(ActivateDestination)

TypeOK ==
    /\ phase \in Phases
    /\ owner \in Owners
    /\ ownerEpoch \in 1..2
    /\ selectedDestination \in Destinations \cup {"None"}
    /\ decision \in Decisions
    /\ observedDecision \in Decisions
    /\ sourceAuthority \in SourceAuthorities
    /\ destinationAuthority \in DestinationAuthorities
    /\ gate \in Gates
    /\ freezeGeneration \in 0..1
    /\ sourceVersion \in 1..MaxSourceVersion
    /\ snapshotVersion \in 0..MaxSourceVersion
    /\ effectCommits \in 0..1
    /\ frozenEffectCommits \in 0..1
    /\ blocker \in BOOLEAN
    /\ quiesced \in BOOLEAN
    /\ destinationReady \in BOOLEAN
    /\ closureRevision \in 0..2
    /\ sourceUp \in BOOLEAN
    /\ destinationUp \in BOOLEAN
    /\ serviceUp \in BOOLEAN
    /\ coordinatorUp \in BOOLEAN
    /\ bindingEpoch \in 1..2

AtMostOneExecutionAuthority ==
    ~(sourceAuthority = "Active" /\ destinationAuthority = "Active")

NoPostFreezeUntrackedEffect ==
    gate = "Closed" => effectCommits = frozenEffectCommits

UnknownDecisionImpliesRemainFrozen ==
    (gate = "Closed" /\ observedDecision = "Unknown")
        => sourceAuthority # "Active"

AbortImpliesNoDestinationAuthority ==
    decision = "Abort" => destinationAuthority # "Active"

CommitImpliesSourceCannotPublish ==
    decision = "Commit" => /\ gate = "Closed"
                           /\ sourceAuthority # "Active"

ActivationImpliesSourceClosure ==
    destinationAuthority = "Active" => /\ sourceAuthority = "Closed"
                                        /\ phase = "DestinationActive"
                                        /\ closureRevision > 0

PreparedBindsFreezeAndDestination ==
    phase \in {"PreparedFrozen", "CommitDecided", "ClosureRetained",
               "SourceClosed", "DestinationActive"}
        => /\ freezeGeneration = 1
           /\ snapshotVersion > 0
           /\ destinationReady
           /\ quiesced
           /\ destinationAuthority \in {"Prepared", "Active"}

NoCommitWithBlocker ==
    decision = "Commit" => ~blocker

RetainedClosureKeepsDestinationInactive ==
    phase = "ClosureRetained" => /\ sourceAuthority = "Frozen"
                                  /\ destinationAuthority = "Prepared"

SingleDecision ==
    /\ decision = "Abort" => owner = "Source"
    /\ decision = "Commit" => owner = selectedDestination

NoForkedAuthorityHistory ==
    destinationAuthority = "Active" => sourceVersion = snapshotVersion

AbortProgress ==
    phase = "AbortDecided" ~> phase = "SourceThawed"

CommitProgress ==
    phase = "CommitDecided" ~> phase = "DestinationActive"

=============================================================================

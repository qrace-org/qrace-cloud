// This code is part of qrace
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE.txt file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! How a job's contents are encrypted, which the cloud does the same way

use qrace_runner::libs::crypto::{JobKey, JobPart, Key, KeyPair, NotOpened};

const JOB_ID: &str = "1a2b";
/// What of a job the cloud encrypts or opens, too
const SHARED: [JobPart; 4] = [
    JobPart::Circuits,
    JobPart::Measurements,
    JobPart::Result,
    JobPart::Reason,
];
/// What the key of 32 sevens encrypts for a pair, which the tests of the cloud have too
const PRIVATE: &str = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";
const PUBLIC: &str = "j0DFrbaPJWJK5bIU6nZ6bslNgp09e14a0bpvPiE4KF8";
const SEALED_KEY: &str = "A8dQhQJruhPMbiW1OmhSFnNEizW-TPZWFxVbfTMdzTfTJGxKjoX7W3pt5q0TF6L0N-IkKAr9ymuDWqdbVD7foFVybrgAuRu3reBSgkeD19g";
const SEALED_RESULT: &str = "ll1-GcpnR7tS-lj329z6n2H931DFic0nbW2RvOrYsiCoDmerCRj7sPtaO6Q";
const SEALED_CIRCUITS: [u8; 44] = [
    152, 248, 108, 203, 48, 97, 113, 118, 137, 4, 135, 109, 10, 175, 77, 221, 132, 164, 15, 197, 5,
    177, 162, 124, 171, 196, 119, 18, 255, 183, 242, 219, 181, 126, 170, 42, 207, 172, 177, 156,
    232, 79, 118, 35,
];

/// The key of the job whose bytes are all alike
fn get_key(job_id: &str, byte: u8) -> JobKey {
    JobKey::new(job_id, Key::read(&[byte; 32]).unwrap())
}

#[test]
fn a_part_of_a_job_opens_with_its_key_as_that_part_alone() {
    let key = get_key(JOB_ID, 7);
    for part in SHARED {
        let text = key.seal_text(part, "bell");
        let file = key.seal_file(part, b"bell");

        assert_eq!(key.open_text(part, &text).unwrap().as_str(), "bell");
        assert_eq!(**key.open_file(part, &file).unwrap(), *b"bell");
        for other in [get_key(JOB_ID, 8), get_key("3c4d", 7)] {
            assert!(other.open_text(part, &text).is_err());
            assert!(other.open_file(part, &file).is_err());
        }
        for other in SHARED.into_iter().filter(|other| *other != part) {
            assert!(key.open_text(other, &text).is_err());
            assert!(key.open_file(other, &file).is_err());
        }
    }
}

#[test]
fn a_file_of_any_length_opens_only_whole_and_in_order() {
    const PIECE: usize = 64 * 1024;
    const SEALED: usize = PIECE + 40;
    let key = get_key(JOB_ID, 7);
    for length in [0, 1, PIECE, PIECE + 1, 3 * PIECE] {
        let content: Vec<u8> = (0..length).map(|place| place as u8).collect();

        let sealed = key.seal_file(JobPart::Measurements, &content);
        let opened = key.open_file(JobPart::Measurements, &sealed).unwrap();

        assert!(*opened == content, "{length}");
        let pieces = length.div_ceil(PIECE).max(1);
        assert_eq!(sealed.len(), length + 40 * pieces);
    }
    let sealed = key.seal_file(JobPart::Measurements, &[1; 2 * PIECE + 5]);
    let (first, rest) = sealed.split_at(SEALED);
    let (second, last) = rest.split_at(SEALED);
    for wrong in [
        &[][..],
        &[first, second].concat(),
        &[first, last].concat(),
        &[second, first, last].concat(),
        &[first, second, last, last].concat(),
        &sealed[..sealed.len() - 1],
    ] {
        let opened = key.open_file(JobPart::Measurements, wrong);
        assert_eq!(opened, Err(NotOpened));
    }
}

#[test]
fn a_key_is_given_to_one_runner_for_one_job() {
    let (runner, other) = (KeyPair::generate(), KeyPair::generate());
    let sealed = get_key(JOB_ID, 7).seal_for(&runner).unwrap();

    let key = JobKey::open(&runner, JOB_ID, &sealed).unwrap();

    let text = key.seal_text(JobPart::Reason, "bell");
    assert!(get_key(JOB_ID, 7).open_text(JobPart::Reason, &text).is_ok());
    assert!(JobKey::open(&other, JOB_ID, &sealed).is_err());
    assert!(JobKey::open(&runner, "3c4d", &sealed).is_err());
}

#[test]
fn a_pair_is_the_same_once_it_was_written_and_read() {
    let pair = KeyPair::generate();

    let read = KeyPair::read_private(&pair.write_private()).unwrap();

    assert_eq!(read.public(), pair.public());
    assert_ne!(KeyPair::generate().public(), pair.public());
    assert!(KeyPair::read_private("none").is_err());
    assert!(!format!("{pair:?}").contains(pair.write_private().as_str()));
}

#[test]
fn what_the_cloud_encrypted_opens() {
    let pair = KeyPair::read_private(PRIVATE).unwrap();
    assert_eq!(pair.public(), PUBLIC);

    let key = JobKey::open(&pair, JOB_ID, SEALED_KEY).unwrap();

    let result = key.open_text(JobPart::Result, SEALED_RESULT).unwrap();
    assert_eq!(*result, "bell");
    let circuits = key.open_file(JobPart::Circuits, &SEALED_CIRCUITS).unwrap();
    assert_eq!(**circuits, *b"bell");
}

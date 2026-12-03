'use strict';
const {test}=require('node:test');const assert=require('node:assert/strict');const {validate}=require('./check-packet.cjs');
const cases=[
  [
    "valid",
    {
      "id": "SI-02",
      "base_sha": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
      "owner": "implementation-seat",
      "reviewer": "review-seat",
      "dependencies": [
        "SI-00"
      ],
      "budget_minutes": 30,
      "objective": "Improve counts error UX",
      "allowed_paths": [
        "prototype/intelligence/ui/index.html",
        "prototype/intelligence/tests/"
      ],
      "acceptance": [
        "Current failed refresh clears previous rows"
      ],
      "test_commands": [
        "node --test prototype/intelligence/tests/ui.test.cjs"
      ],
      "stop_condition": "Stop if backend changes are required",
      "rollback": "Revert reviewed patch"
    },
    [
      "prototype/intelligence/ui/index.html"
    ],
    true
  ],
  [
    "reviewer collision",
    {
      "id": "SI-02",
      "base_sha": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
      "owner": "implementation-seat",
      "reviewer": " IMPLEMENTATION-SEAT ",
      "dependencies": [
        "SI-00"
      ],
      "budget_minutes": 30,
      "objective": "Improve counts error UX",
      "allowed_paths": [
        "prototype/intelligence/ui/index.html",
        "prototype/intelligence/tests/"
      ],
      "acceptance": [
        "Current failed refresh clears previous rows"
      ],
      "test_commands": [
        "node --test prototype/intelligence/tests/ui.test.cjs"
      ],
      "stop_condition": "Stop if backend changes are required",
      "rollback": "Revert reviewed patch"
    },
    [],
    false
  ],
  [
    "traversal",
    {
      "id": "SI-02",
      "base_sha": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
      "owner": "implementation-seat",
      "reviewer": "review-seat",
      "dependencies": [
        "SI-00"
      ],
      "budget_minutes": 30,
      "objective": "Improve counts error UX",
      "allowed_paths": [
        "prototype/intelligence/ui/index.html",
        "prototype/intelligence/tests/"
      ],
      "acceptance": [
        "Current failed refresh clears previous rows"
      ],
      "test_commands": [
        "node --test prototype/intelligence/tests/ui.test.cjs"
      ],
      "stop_condition": "Stop if backend changes are required",
      "rollback": "Revert reviewed patch"
    },
    [
      "prototype/intelligence/tests/../src/main.rs"
    ],
    false
  ],
  [
    "out-of-scope",
    {
      "id": "SI-02",
      "base_sha": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
      "owner": "implementation-seat",
      "reviewer": "review-seat",
      "dependencies": [
        "SI-00"
      ],
      "budget_minutes": 30,
      "objective": "Improve counts error UX",
      "allowed_paths": [
        "prototype/intelligence/ui/index.html",
        "prototype/intelligence/tests/"
      ],
      "acceptance": [
        "Current failed refresh clears previous rows"
      ],
      "test_commands": [
        "node --test prototype/intelligence/tests/ui.test.cjs"
      ],
      "stop_condition": "Stop if backend changes are required",
      "rollback": "Revert reviewed patch"
    },
    [
      "prototype/intelligence/src/main.rs"
    ],
    false
  ],
  [
    "prefix collision",
    {
      "id": "SI-02",
      "base_sha": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
      "owner": "implementation-seat",
      "reviewer": "review-seat",
      "dependencies": [
        "SI-00"
      ],
      "budget_minutes": 30,
      "objective": "Improve counts error UX",
      "allowed_paths": [
        "prototype/intelligence/ui/index.html",
        "prototype/intelligence/tests/"
      ],
      "acceptance": [
        "Current failed refresh clears previous rows"
      ],
      "test_commands": [
        "node --test prototype/intelligence/tests/ui.test.cjs"
      ],
      "stop_condition": "Stop if backend changes are required",
      "rollback": "Revert reviewed patch"
    },
    [
      "prototype/intelligence/tests-extra/x"
    ],
    false
  ],
  [
    "directory scope",
    {
      "id": "SI-02",
      "base_sha": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
      "owner": "implementation-seat",
      "reviewer": "review-seat",
      "dependencies": [
        "SI-00"
      ],
      "budget_minutes": 30,
      "objective": "Improve counts error UX",
      "allowed_paths": [
        "prototype/intelligence/ui/index.html",
        "prototype/intelligence/tests/"
      ],
      "acceptance": [
        "Current failed refresh clears previous rows"
      ],
      "test_commands": [
        "node --test prototype/intelligence/tests/ui.test.cjs"
      ],
      "stop_condition": "Stop if backend changes are required",
      "rollback": "Revert reviewed patch"
    },
    [
      "prototype/intelligence/tests/ui.test.cjs"
    ],
    true
  ],
  [
    "bad base",
    {
      "id": "SI-02",
      "base_sha": "main",
      "owner": "implementation-seat",
      "reviewer": "review-seat",
      "dependencies": [
        "SI-00"
      ],
      "budget_minutes": 30,
      "objective": "Improve counts error UX",
      "allowed_paths": [
        "prototype/intelligence/ui/index.html",
        "prototype/intelligence/tests/"
      ],
      "acceptance": [
        "Current failed refresh clears previous rows"
      ],
      "test_commands": [
        "node --test prototype/intelligence/tests/ui.test.cjs"
      ],
      "stop_condition": "Stop if backend changes are required",
      "rollback": "Revert reviewed patch"
    },
    [],
    false
  ],
  [
    "self dependency",
    {
      "id": "SI-02",
      "base_sha": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
      "owner": "implementation-seat",
      "reviewer": "review-seat",
      "dependencies": [
        "SI-02"
      ],
      "budget_minutes": 30,
      "objective": "Improve counts error UX",
      "allowed_paths": [
        "prototype/intelligence/ui/index.html",
        "prototype/intelligence/tests/"
      ],
      "acceptance": [
        "Current failed refresh clears previous rows"
      ],
      "test_commands": [
        "node --test prototype/intelligence/tests/ui.test.cjs"
      ],
      "stop_condition": "Stop if backend changes are required",
      "rollback": "Revert reviewed patch"
    },
    [],
    false
  ],
  [
    "Windows backslash",
    {
      "id": "SI-02",
      "base_sha": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
      "owner": "implementation-seat",
      "reviewer": "review-seat",
      "dependencies": [
        "SI-00"
      ],
      "budget_minutes": 30,
      "objective": "Improve counts error UX",
      "allowed_paths": [
        "prototype/intelligence/ui/index.html",
        "prototype/intelligence/tests/"
      ],
      "acceptance": [
        "Current failed refresh clears previous rows"
      ],
      "test_commands": [
        "node --test prototype/intelligence/tests/ui.test.cjs"
      ],
      "stop_condition": "Stop if backend changes are required",
      "rollback": "Revert reviewed patch"
    },
    [
      "prototype\\intelligence\\tests\\x"
    ],
    false
  ],
  [
    "budget",
    {
      "id": "SI-02",
      "base_sha": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
      "owner": "implementation-seat",
      "reviewer": "review-seat",
      "dependencies": [
        "SI-00"
      ],
      "budget_minutes": 0,
      "objective": "Improve counts error UX",
      "allowed_paths": [
        "prototype/intelligence/ui/index.html",
        "prototype/intelligence/tests/"
      ],
      "acceptance": [
        "Current failed refresh clears previous rows"
      ],
      "test_commands": [
        "node --test prototype/intelligence/tests/ui.test.cjs"
      ],
      "stop_condition": "Stop if backend changes are required",
      "rollback": "Revert reviewed patch"
    },
    [],
    false
  ],
  [
    "root scope",
    {
      "id": "SI-02",
      "base_sha": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
      "owner": "implementation-seat",
      "reviewer": "review-seat",
      "dependencies": [
        "SI-00"
      ],
      "budget_minutes": 30,
      "objective": "Improve counts error UX",
      "allowed_paths": [
        "/"
      ],
      "acceptance": [
        "Current failed refresh clears previous rows"
      ],
      "test_commands": [
        "node --test prototype/intelligence/tests/ui.test.cjs"
      ],
      "stop_condition": "Stop if backend changes are required",
      "rollback": "Revert reviewed patch"
    },
    [],
    false
  ],
  [
    "invalid changed paths",
    {
      "id": "SI-02",
      "base_sha": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
      "owner": "implementation-seat",
      "reviewer": "review-seat",
      "dependencies": [
        "SI-00"
      ],
      "budget_minutes": 30,
      "objective": "Improve counts error UX",
      "allowed_paths": [
        "prototype/intelligence/ui/index.html",
        "prototype/intelligence/tests/"
      ],
      "acceptance": [
        "Current failed refresh clears previous rows"
      ],
      "test_commands": [
        "node --test prototype/intelligence/tests/ui.test.cjs"
      ],
      "stop_condition": "Stop if backend changes are required",
      "rollback": "Revert reviewed patch"
    },
    "prototype/intelligence/ui/index.html",
    false
  ],
  [
    "git scope",
    {
      "id": "SI-02",
      "base_sha": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
      "owner": "implementation-seat",
      "reviewer": "review-seat",
      "dependencies": [
        "SI-00"
      ],
      "budget_minutes": 30,
      "objective": "Improve counts error UX",
      "allowed_paths": [
        ".git/"
      ],
      "acceptance": [
        "Current failed refresh clears previous rows"
      ],
      "test_commands": [
        "node --test prototype/intelligence/tests/ui.test.cjs"
      ],
      "stop_condition": "Stop if backend changes are required",
      "rollback": "Revert reviewed patch"
    },
    [],
    false
  ]
];
for(const [name,packet,paths,ok] of cases)test(name,()=>assert.equal(validate(packet,paths).length===0,ok));

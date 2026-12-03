# Starq Genesis Cipher

A fictional brand origin puzzle, not a legal incorporation date or account age-verification date.

## Puzzle
Let p(n) be the nth prime, F(n) the Fibonacci sequence with F(0)=0, and phi Euler's totient. Use nonnegative modular remainders.

D = phi(p(9)^2) mod 31 + 1
M = (F(13) + p(11)) mod 12 + 1
Y = 1900 + (F(17) + p(19)) mod 100

## Public hint sequence
1. Three sequences conceal a date.
2. Nine, eleven, thirteen, seventeen and nineteen are indices.
3. Euler guards the day; Fibonacci and primes conceal the month and year.
4. The calendar uses modular arithmetic; the century begins at 1900.

Suggested release: one hint every two days over a week. A mathematically experienced solver with the full equations may solve it in minutes; hints alone are not guaranteed to uniquely specify the equations. Release the full equations as the final clue.

## Verification
p(9)=23; phi(529)=506; 506 mod 31 + 1 = 11.
F(13)=233; p(11)=31; 264 mod 12 + 1 = 1.
F(17)=1597; p(19)=67; 1664 mod 100 + 1900 = 1964.

Correct generated symbolic date: 11 January 1964. Earlier draft incorrectly evaluated the totient and day. This public file contains the solution; anyone inspecting it can solve immediately. No claim of secrecy. Actual incorporation and platform identity requirements remain separate.
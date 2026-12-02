kind: fix

- Merge queue health (`H`) reads four pages at once, so this year and last year load in under
  half the time. When GitHub's rate limit answers, the popup says it is waiting and reads
  one page at a time; a page lost to a network drop is read again instead of failing the year.
